

use super::*;
use std::cell::Cell;
use std::rc::Rc;


const WIDTH: f32 = 11.;
const SHORTEST: f32 = 28.;
const EDGE: f32 = 3.;

#[derive(Clone, Default)]
pub(super) struct Scroll {
    handle: ScrollHandle,
    
    shift: Rc<Cell<Option<f32>>>,
    highlighted: Rc<Cell<bool>>,
}


struct Track {
    cursor: f32,
    long: f32,
    
    space: f32,
}

impl Track {
    
    fn count(path_set: f32, visible: f32, leftover: f32, position: f32) -> Option<Self> {
        if leftover < 1. || path_set <= SHORTEST {
            return None;
        }
        let long = (path_set * visible / (visible + leftover)).max(SHORTEST);
        let space = path_set - long;
        Some(Self { cursor: (position / leftover).clamp(0., 1.) * space, long, space })
    }
}



fn less_visible(up: f32, via: f32) -> f32 {
    const TITLE: f32 = 30.;
    const GAP: f32 = 10.;
    (via + GAP).min(up - TITLE).max(0.)
}

impl Scroll {
    pub(super) fn viewport(&self) -> Bounds<Pixels> {
        self.handle.bounds()
    }

    pub(super) fn to_row(&self, index: usize) {
        self.handle.scroll_to_item(index);
    }

    pub(super) fn to_up(&self) {
        self.restore(Point::default());
    }

    pub(super) fn position(&self) -> Point<Pixels> {
        self.handle.offset()
    }

    pub(super) fn restore(&self, position: Point<Pixels>) {
        self.handle.set_offset(position);
    }

    
    pub(super) fn reveal(&self, up: Pixels, below: Pixels) {
        let visible = self.handle.bounds();
        let shift = less_visible(f32::from(up - visible.top()), f32::from(below - visible.bottom()));
        if shift > 0. {
            let current = self.position();
            self.restore(point(current.x, current.y - px(shift)));
        }
    }

    fn track(&self, area: Bounds<Pixels>) -> Option<Track> {
        let height = f32::from(area.size.height);
        Track::count(height - 2. * EDGE, height, self.handle.max_offset().height.into(), -f32::from(self.handle.offset().y))
    }

    
    fn to(&self, y: f32, b: &Track) {
        if b.space > 0. {
            let position = (y / b.space).clamp(0., 1.) * f32::from(self.handle.max_offset().height);
            self.handle.set_offset(point(self.handle.offset().x, px(-position)));
        }
    }

    
    pub(super) fn wrap(&self, p: &Palette, content: Stateful<Div>) -> Div {
        div().relative().flex().flex_col().min_h_0()
            .child(content.flex_grow().min_h_0().overflow_y_scroll().track_scroll(&self.handle))
            .child(self.marker(p).absolute().top_0().bottom_0().right_0().w(px(WIDTH)))
    }

    fn marker(&self, p: &Palette) -> Canvas<Option<(Hitbox, Track)>> {
        let (this, when_ready, color) = (self.clone(), self.clone(), p.dim);
        canvas(
            
            move |area, window, _| Some((window.insert_hitbox(area, HitboxBehavior::BlockMouseExceptScroll), when_ready.track(area)?)),
            move |area, ready, window, _| {
                let Some((hit, b)) = ready else {
                    this.shift.set(None);
                    return;
                };
                let active = this.shift.get().is_some() || hit.is_hovered(window);
                this.highlighted.set(active);
                let bold = if active { 7. } else { 5. };
                let box_ = Bounds::new(point(area.right() - px(bold + 2.), area.top() + px(EDGE + b.cursor)), size(px(bold), px(b.long)));
                window.paint_quad(fill(box_, Rgba { a: if active { 0.75 } else { 0.45 }, ..color }).corner_radii(px(bold / 2.)));

                let y = move |m: Point<Pixels>| f32::from(m.y - area.top()) - EDGE;
                let (g, press) = (this.clone(), hit.clone());
                window.on_mouse_event(move |e: &MouseDownEvent, phase, window, cx| {
                    let (Some(b), true) = (g.track(area), phase.bubble() && e.button == MouseButton::Left && press.is_hovered(window)) else { return };
                    let gap = y(e.position) - b.cursor;
                    
                    let gap = if (0. ..=b.long).contains(&gap) { gap } else { b.long / 2. };
                    g.shift.set(Some(gap));
                    g.to(y(e.position) - gap, &b);
                    cx.stop_propagation();
                    window.refresh();
                });
                let g = this.clone();
                window.on_mouse_event(move |e: &MouseMoveEvent, phase, window, cx| {
                    if !phase.bubble() {
                        return;
                    }
                    if e.pressed_button != Some(MouseButton::Left) {
                        g.shift.set(None);
                    }
                    if let (Some(gap), Some(b)) = (g.shift.get(), g.track(area)) {
                        g.to(y(e.position) - gap, &b);
                        cx.stop_propagation();
                        window.refresh();
                    } else if hit.is_hovered(window) != g.highlighted.get() {
                        window.refresh();
                    }
                });
                window.on_mouse_event(move |_: &MouseUpEvent, phase, window, _| {
                    if phase.bubble() && this.shift.take().is_some() {
                        window.refresh();
                    }
                });
            },
        )
    }
}

#[cfg(test)]
mod test {
    use super::{Track, less_visible};

    #[test]
    fn which_opened_scrolled_enough() {
        assert_eq!(less_visible(100., -50.), 0.); 
        assert_eq!(less_visible(300., 40.), 50.);
        assert_eq!(less_visible(130., 400.), 100.); 
        assert_eq!(less_visible(10., 400.), 0.);
    }

    #[test]
    fn track_following_position_and_not_exists_if_all_visible() {
        assert!(Track::count(400., 400., 0., 0.).is_none());
        let at = |position: f32| Track::count(400., 400., 1200., position).map(|b| (b.cursor, b.long)).unwrap();
        assert_eq!((at(0.), at(600.), at(1200.)), ((0., 100.), (150., 100.), (300., 100.)));
        
        let b = Track::count(400., 400., 400_000., 400_000.).unwrap();
        assert_eq!((b.long, b.cursor + b.long), (super::SHORTEST, 400.));
    }
}
