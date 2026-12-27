

use super::*;
use std::cell::Cell;
use std::rc::Rc;
use std::time::Instant;


pub(super) const FAST: Duration = Duration::from_millis(200);

const PAGE: Duration = Duration::from_millis(260);

pub(super) const CALM: Duration = Duration::from_millis(600);

thread_local! {
    static ANIMATION: Cell<bool> = const { Cell::new(true) };
}

#[cfg(all(target_os = "macos", not(test)))]
unsafe extern "C" {
    fn togok_reduce_motion() -> bool;
}


pub(super) fn refresh_animation() -> bool {
    
    #[cfg(all(target_os = "macos", not(test)))]
    let active = !unsafe { togok_reduce_motion() };
    #[cfg(all(not(target_os = "macos"), not(test)))]
    let active = true;
    #[cfg(test)]
    let active = false; 
    ANIMATION.replace(active) != active
}

pub(super) fn allowed_animation() -> bool {
    ANIMATION.get()
}



#[derive(Clone, Copy)]
struct Transition<const M: usize> {
    from: [f32; M],
    to: [f32; M],
    start: Instant,
    old: Duration,
}

impl<const M: usize> Transition<M> {
    fn quiet(at: [f32; M], old: Duration, current: Instant) -> Self {
        Self { from: at, to: at, start: current, old }
    }

    fn destination(&mut self, to: [f32; M], current: Instant) {
        if !allowed_animation() {
            *self = Self::quiet(to, self.old, current);
        } else if to != self.to {
            (self.from, self.to, self.start) = (self.at(current).0, to, current);
        }
    }

    
    fn at(&self, current: Instant) -> ([f32; M], bool) {
        let t = current.saturating_duration_since(self.start).as_secs_f32() / self.old.as_secs_f32();
        if t >= 1. || self.from == self.to {
            return (self.to, true);
        }
        let t = 1. - (1. - t).powi(4); 
        (std::array::from_fn(|i| self.from[i] + (self.to[i] - self.from[i]) * t), false)
    }
}

type Layout<S> = Box<dyn FnOnce(Option<S>, &mut Window) -> (AnyElement, S)>;


pub(super) struct Remember<S> {
    id: ElementId,
    layout: Option<Layout<S>>,
}

impl<S: 'static> IntoElement for Remember<S> {
    type Element = Self;

    fn into_element(self) -> Self {
        self
    }
}

impl<S: 'static> Element for Remember<S> {
    type RequestLayoutState = AnyElement;
    type PrepaintState = ();

    fn id(&self) -> Option<ElementId> {
        Some(self.id.clone())
    }

    fn source_location(&self) -> Option<&'static std::panic::Location<'static>> {
        None
    }

    fn request_layout(&mut self, id: Option<&GlobalElementId>, _: Option<&InspectorElementId>, window: &mut Window, cx: &mut App) -> (LayoutId, AnyElement) {
        let layout = self.layout.take().expect("disusun sekali per bingkai");
        window.with_element_state(id.expect("selalu punya id"), |old, window| {
            let (mut content, new) = layout(old, window);
            ((content.request_layout(window, cx), content), new)
        })
    }

    fn prepaint(&mut self, _: Option<&GlobalElementId>, _: Option<&InspectorElementId>, _: Bounds<Pixels>, content: &mut AnyElement, window: &mut Window, cx: &mut App) {
        content.prepaint(window, cx);
    }

    fn paint(&mut self, _: Option<&GlobalElementId>, _: Option<&InspectorElementId>, _: Bounds<Pixels>, content: &mut AnyElement, _: &mut (), window: &mut Window, cx: &mut App) {
        content.paint(window, cx);
    }
}



pub(super) fn moving<E: IntoElement, const M: usize>(
    id: impl Into<ElementId>, cursor: Option<[f32; M]>, to: [f32; M], old: Duration, layout: impl FnOnce([f32; M]) -> E + 'static,
) -> Remember<impl Copy + 'static> {
    let layout: Layout<Transition<M>> = Box::new(move |s, window| {
        let current = Instant::now();
        let mut s = s.unwrap_or_else(|| Transition::quiet(cursor.unwrap_or(to), old, current));
        s.destination(to, current);
        let (value, until) = s.at(current);
        if !until {
            window.request_animation_frame();
        }
        (layout(value).into_any_element(), s)
    });
    Remember { id: id.into(), layout: Some(layout) }
}

pub(super) struct Fold {
    animation: Transition<1>,
    
    height: Rc<Cell<f32>>,
}



pub(super) fn fold(id: impl Into<ElementId>, open: bool, new: bool, scroll: Option<Scroll>, content: impl IntoElement) -> Remember<Fold> {
    let content = div().flex_none().flex().flex_col().child(content);
    let to = if open { 1. } else { 0. };
    let layout: Layout<Fold> = Box::new(move |s, window| {
        let current = Instant::now();
        let cursor = if new && allowed_animation() { 1. - to } else { to };
        let mut s = s.unwrap_or_else(|| Fold { animation: Transition::quiet([cursor], FAST, current), height: Rc::default() });
        s.animation.destination([to], current);
        let ([t], until) = s.animation.at(current);
        let outside = div().flex_none().flex().flex_col().child(content);
        if until && open {
            return (outside.into_any_element(), s); 
        }
        if !until {
            window.request_animation_frame();
        }
        let (height, measure) = (s.height.get() * t, s.height.clone());
        let outside = outside.overflow_hidden().h(px(height)).opacity(t).on_children_prepainted(move |area, _, _| {
            let Some(d) = area.first() else { return };
            measure.set(d.size.height.into());
            if let Some(g) = scroll.as_ref().filter(|_| open) {
                g.reveal(d.top(), d.top() + px(height));
            }
        });
        (outside.into_any_element(), s)
    });
    Remember { id: id.into(), layout: Some(layout) }
}


pub(super) fn row_from(fold: &ElementId) -> ElementId {
    ElementId::NamedChild(Box::new(fold.clone()), "baris".into())
}


pub(super) fn enter(id: impl Into<ElementId>, direction: (f32, f32), d: Div) -> AnyElement {
    if !allowed_animation() {
        return d.into_any_element();
    }
    d.with_animation(id, Animation::new(PAGE).with_easing(ease_out_quint()), move |d, t| {
        d.relative().left(px(direction.0 * (1. - t))).top(px(direction.1 * (1. - t))).opacity(t)
    })
    .into_any_element()
}


pub(super) fn direction(from: Screen, to: Screen) -> (f32, f32) {
    let order = |l: Screen| MENU.iter().position(|m| m.0 == l.parent());
    if from != to && to.parent() == from {
        (18., 0.)
    } else if from != to && from.parent() == to {
        (-18., 0.)
    } else if order(to) >= order(from) {
        (0., 10.)
    } else {
        (0., -10.)
    }
}

impl AppWindow {
    
    pub(super) fn fold(&mut self, id: ElementId, cx: &mut Context<Self>) {
        if !allowed_animation() || self.keyboard {
            self.collapsed.remove(&id);
            cx.notify();
            return;
        }
        let current = Instant::now();
        self.collapsed.insert(id.clone(), current);
        Self::after_animation(cx, move |s| {
            if s.collapsed.get(&id) == Some(&current) {
                s.collapsed.remove(&id);
            }
        });
    }

    
    pub(super) fn after_animation(cx: &mut Context<Self>, f: impl FnOnce(&mut Self) + 'static) {
        cx.spawn(async move |this, cx| {
            cx.background_executor().timer(FAST + Duration::from_millis(60)).await;
            let _ = this.update(cx, |s, cx| {
                f(s);
                cx.notify();
            });
        })
        .detach();
        cx.notify();
    }
}

#[cfg(test)]
mod test {
    use super::{Duration, Instant, Screen, MENU, Transition, direction};

    #[test]
    fn animation_reversed_from_place_last_and_always_until() {
        let t0 = Instant::now();
        let ms = |n| t0 + Duration::from_millis(n);
        let mut g = Transition::quiet([0., 10.], Duration::from_millis(200), t0);
        assert_eq!(g.at(ms(50)), ([0., 10.], true)); 
        g.destination([1., 0.], t0);
        let ([a, b], until) = g.at(ms(60));
        assert!((0.5..1.).contains(&a) && (0. ..5.).contains(&b) && !until);
        
        g.destination([0., 10.], ms(60));
        assert_eq!(g.at(ms(60)).0, [a, b]);
        assert!(g.at(ms(100)).0[0] < a);
        assert_eq!(g.at(ms(260)), ([0., 10.], true));
        
        g.destination([0., 10.], ms(300));
        assert_eq!(g.at(ms(300)), ([0., 10.], true));
    }

    #[test]
    fn reduce_motion_finishing_animation_which_ongoing() {
        let t = Instant::now();
        let mut g = Transition::quiet([0.], super::CALM, t);
        g.destination([1.], t);
        let current = t + super::FAST;
        assert!(!g.at(current).1);
        let previous = super::ANIMATION.replace(false);
        g.destination([1.], current);
        let outcome = g.at(current);
        g.destination([2.], current);
        super::ANIMATION.set(previous);
        assert_eq!(outcome, ([1.], true));
        assert_eq!(g.at(current), ([2.], true));
    }

    #[test]
    fn direction_following_placement_page() {
        use Screen::*;
        assert!(direction(Developer, Kind(1)).0 > 0. && direction(Kind(1), Developer).0 < 0.);
        assert!(direction(Main, Detail(1)).0 > 0. && direction(Operation(3), History).0 < 0.);
        assert!(direction(Main, Trash).1 > 0. && direction(Settings, AppEntry).1 < 0.);
        
        assert!(direction(Main, Operation(3)).1 > 0.);
        assert!(MENU.iter().all(|m| m.0.parent() == m.0));
    }
}
