

use super::*;
use serde::{Deserialize, Serialize};
use std::fs;
use std::rc::Rc;

const CURSOR: (f32, f32) = (900., 540.);
pub(super) const SMALLEST: (f32, f32) = (800., 480.);
const FALLBACK: (f32, f32) = (1536., 864.);

const HANDLE: (f32, f32) = (120., 40.);

const EDGE: f32 = 40.;

const DELAY_SAVE: Duration = Duration::from_millis(500);


#[derive(Clone, Debug, PartialEq, Serialize, Deserialize)]
pub(super) struct Placement {
    #[serde(rename = "display")]
    screen: String,
    x: f32,
    y: f32,
    #[serde(rename = "width")]
    width: f32,
    #[serde(rename = "height")]
    height: f32,
}

fn file(cfg: &Config) -> PathBuf {
    cfg.home.join(crate::channel::DATA_DIR).join("window.json")
}

fn name_screen(d: &Rc<dyn PlatformDisplay>) -> Option<String> {
    d.uuid().ok().map(|u| u.to_string())
}

impl Placement {
    fn load(cfg: &Config) -> Option<Self> {
        serde_json::from_slice(&fs::read(file(cfg)).ok()?).ok()
    }

    fn save(&self, cfg: &Config) -> std::io::Result<()> {
        let file = file(cfg);
        fs::create_dir_all(file.parent().unwrap_or(&cfg.home))?;
        let tmp = file.with_extension("tmp");
        fs::write(&tmp, serde_json::to_vec_pretty(self)?)?;
        fs::rename(tmp, file)
    }

    
    fn fallback(&self) -> bool {
        (self.width - FALLBACK.0).abs() <= 8. && (self.height - FALLBACK.1).abs() <= 8.
    }

    fn area(&self, screen: Bounds<Pixels>, screen_same: bool) -> Bounds<Pixels> {
        let (ox, oy) = (f32::from(screen.origin.x), f32::from(screen.origin.y));
        let (l, t) = (f32::from(screen.size.width), f32::from(screen.size.height));
        let load = |content: f32, smallest: f32, space: f32| content.min(space).max(smallest);
        let (width, height) = (load(self.width, SMALLEST.0, l), load(self.height, SMALLEST.1, t));
        let reachable = self.x + width >= ox + HANDLE.0 && self.x <= ox + l - HANDLE.0 && self.y >= oy && self.y <= oy + t - HANDLE.1;
        if screen_same && reachable {
            return Bounds::new(point(px(self.x), px(self.y)), size(px(width), px(height)));
        }
        let height = load(height, SMALLEST.1, t - 2. * EDGE);
        let center = |leftover: f32, start: f32| px(start + (leftover / 2.).floor().max(0.));
        Bounds::new(point(center(l - width, ox), center(t - height, oy)), size(px(width), px(height)))
    }
}


#[derive(Default)]
pub(super) struct Note {
    new: Option<Placement>,
    wait: Option<Task<()>>,
}

pub(super) fn options_cursor(cfg: &Config, cx: &App) -> WindowOptions {
    let normal = options(cx, CURSOR.0, CURSOR.1);
    let Some(placement) = Placement::load(cfg) else { return normal };
    if placement.fallback() { return normal; }
    let origin = cx.displays().into_iter().find(|d| name_screen(d).is_some_and(|n| n == placement.screen));
    let screen_same = origin.is_some();
    let Some(screen) = origin.or_else(|| cx.primary_display()) else { return normal };
    WindowOptions {
        window_bounds: Some(WindowBounds::Windowed(placement.area(screen.bounds(), screen_same))),
        display_id: Some(screen.id()),
        ..normal
    }
}

impl AppWindow {
    pub(super) fn remember_placement(window: &mut Window, cx: &mut Context<Self>) {
        cx.observe_window_bounds(window, |s, w, cx| s.placement_changed(w, cx)).detach();
        
        cx.on_release(|s, _| s.write_placement()).detach();
    }

    fn placement_changed(&mut self, w: &Window, cx: &mut Context<Self>) {
        let Some(screen) = w.display(cx).as_ref().and_then(name_screen) else { return };
        
        let b = w.window_bounds().get_bounds();
        self.placement.new = Some(Placement { screen, x: b.origin.x.into(), y: b.origin.y.into(), width: b.size.width.into(), height: b.size.height.into() });
        self.placement.wait = Some(cx.spawn(async move |this, cx| {
            cx.background_executor().timer(DELAY_SAVE).await;
            let _ = this.update(cx, |s, _| s.write_placement());
        }));
    }

    fn write_placement(&mut self) {
        if let Some(l) = self.placement.new.take() {
            let _ = l.save(&self.hub.cfg);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{Bounds, Config, Placement, file, fs, point, px, size};

    fn at(x: f32, y: f32, width: f32, height: f32, screen: (f32, f32), same: bool) -> [f32; 4] {
        at_on(x, y, width, height, (0., 0.), screen, same)
    }

    fn at_on(x: f32, y: f32, width: f32, height: f32, origin: (f32, f32), screen: (f32, f32), same: bool) -> [f32; 4] {
        let screen = Bounds::new(point(px(origin.0), px(origin.1)), size(px(screen.0), px(screen.1)));
        let b = Placement { screen: "a".into(), x, y, width, height }.area(screen, same);
        [b.origin.x, b.origin.y, b.size.width, b.size.height].map(f32::from)
    }

    #[test]
    fn placement_kept_while_still_reachable() {
        let screen = (1440., 900.);
        assert_eq!(at(100., 60., 1000., 700., screen, true), [100., 60., 1000., 700.]);
        
        assert_eq!(at(-600., 60., 1000., 700., screen, true), [-600., 60., 1000., 700.]);
        
        assert_eq!(at(0., 33., 1440., 867., screen, true), [0., 33., 1440., 867.]);
    }

    #[test]
    fn app_window_at_outside_screen_moved_to_center() {
        let screen = (1440., 900.);
        for (x, y) in [(-950., 60.), (1400., 60.), (100., 880.), (100., -20.), (f32::INFINITY, 0.), (f32::NAN, 0.)] {
            assert_eq!(at(x, y, 1000., 700., screen, true), [220., 100., 1000., 700.]);
        }
        
        assert_eq!(at(100., 60., 1000., 700., screen, false), [220., 100., 1000., 700.]);
        assert_eq!(at(100., 60., 2400., 1300., screen, false), [0., 40., 1440., 820.]);
        assert_eq!(at(100., 60., 10., f32::NAN, screen, false)[2], 800.);
        assert_eq!(at_on(-1748., 174., 900., 540., (-1920., 26.), (1920., 1080.), true), [-1748., 174., 900., 540.]);
        assert_eq!(at_on(100., 60., 900., 540., (-1920., 26.), (1920., 1080.), true), [-1410., 296., 900., 540.]);
    }

    #[test]
    fn fallback_size_is_treated_as_unset() {
        let placed = |width, height| Placement { screen: "a".into(), x: 10., y: 20., width, height }.fallback();
        assert!(placed(1532., 862.));
        assert!(placed(1536., 864.));
        assert!(!placed(900., 540.));
        assert!(!placed(1100., 700.));
    }

    #[test]
    fn file_broken_ignored() {
        let t = tempfile::tempdir().unwrap();
        let cfg = Config::load_from(t.path()).unwrap();
        assert_eq!(Placement::load(&cfg), None);
        let l = Placement { screen: "a".into(), x: 1.5, y: 2., width: 900., height: 540. };
        l.save(&cfg).unwrap();
        assert_eq!(Placement::load(&cfg), Some(l));
        fs::write(file(&cfg), "{\"x\": \"kiri\"}").unwrap();
        assert_eq!(Placement::load(&cfg), None);
    }
}
