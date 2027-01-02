use super::*;
use std::path::Path;
use std::time::Instant;

#[cfg(windows)]
type Icon = Arc<RenderImage>;
#[cfg(not(windows))]
type Icon = Arc<Image>;

#[derive(Default)]
pub(super) struct AppIcons {
    generation: u64,
    images: HashMap<PathBuf, Option<Icon>>,
}

impl AppIcons {
    pub fn get(&self, generation: u64, path: &Path) -> Option<&Icon> {
        if generation != self.generation {
            return None;
        }
        self.images.get(path)?.as_ref()
    }
}

#[derive(Clone)]
pub(super) struct IconRequest {
    path: PathBuf,
    source: Option<PathBuf>,
    verified: bool,
}

impl IconRequest {
    pub fn new(app: &AppEntry) -> Self {
        Self {
            path: app.path.clone(),
            source: app.display_icon.clone(),
            verified: !app.unverified && !app.leftover,
        }
    }

    #[cfg(windows)]
    fn load(&self) -> Option<Icon> {
        let (width, height, mut rgba) = self
            .source
            .as_deref()
            .filter(|p| p.is_file())
            .and_then(crate::sys::app_pixels)
            .or_else(|| self.verified.then(|| crate::sys::app_pixels(&self.path)).flatten())?;
        // GPUI's renderer consumes BGRA, not PNG.
        for pixel in rgba.chunks_exact_mut(4) {
            pixel.swap(0, 2);
        }
        let frame = image::Frame::new(image::RgbaImage::from_raw(width, height, rgba)?);
        Some(Arc::new(RenderImage::new([frame])))
    }

    #[cfg(not(windows))]
    fn load(&self) -> Option<Icon> {
        let path = self.source.as_deref().or(self.verified.then_some(self.path.as_path()))?;
        let png = crate::apps::icon(path)?;
        Some(Arc::new(Image::from_bytes(ImageFormat::Png, png)))
    }
}

impl AppWindow {
    pub(super) fn prioritize_apps(
        &self,
        generation: u64,
        rows: Vec<Option<IconRequest>>,
        cx: &mut Context<Self>,
        content: Div,
    ) -> Div {
        let this = cx.weak_entity();
        let scroll = self.scroll.clone();
        let detail = self.app_open.clone();
        let hub = self.hub.clone();
        content.on_children_prepainted(move |bounds, window, cx| {
            let viewport = scroll.viewport();
            let mut order = Vec::new();
            let mut visible = Vec::new();
            for (row, area) in rows.iter().zip(bounds) {
                let Some(row) = row else { continue };
                if detail.as_ref() == Some(&row.path) || viewport.intersects(&area) {
                    visible.push(row.clone());
                } else {
                    order.push(row.path.clone());
                }
            }
            visible.sort_by_key(|r| detail.as_ref() != Some(&r.path));
            order.reverse();
            order.extend(visible.iter().rev().map(|r| r.path.clone()));
            hub.app_priority.update(order);
            let this = this.clone();
            window.defer(cx, move |_, cx| {
                let _ = this.update(cx, |s, cx| s.load_visible_icons(generation, visible, cx));
            });
        })
    }

    fn load_visible_icons(&mut self, generation: u64, mut requests: Vec<IconRequest>, cx: &mut Context<Self>) {
        if generation != self.hub.view().app_generation {
            return;
        }
        if generation != self.icon.generation {
            self.icon = AppIcons {
                generation,
                ..Default::default()
            };
        }
        requests.retain(|row| {
            if self.icon.images.contains_key(&row.path) {
                return false;
            }
            self.icon.images.insert(row.path.clone(), None);
            true
        });
        if requests.is_empty() {
            return;
        }
        let start = Instant::now();
        let task = cx.background_executor().spawn(async move {
            requests
                .into_iter()
                .map(|row| {
                    let image = row.load();
                    (row.path, image)
                })
                .collect::<Vec<_>>()
        });
        cx.spawn(async move |this, cx| {
            let images = task.await;
            let _ = this.update(cx, |s, cx| {
                if generation == s.icon.generation {
                    crate::apps::timing("viewport icons", start, images.len());
                    s.icon.images.extend(images);
                    cx.notify();
                }
            });
        })
        .detach();
    }
}
