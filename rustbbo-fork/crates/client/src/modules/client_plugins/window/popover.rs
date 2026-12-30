use std::borrow::Cow;

use plugins::ui::{Kind, Widget};
use render::Quad;
use ui::animation::easing::Easing;
use ui::layout::Node;
use ui::param::PARENT_CONTEXT;
use ui::skin::Rect;
use ui::window::{Context, Window};

use super::board::{Board, Hanging};
use super::strip::{CURVE, Joint};
use crate::host::{Ctx, Frame};
use crate::modules::client_plugins::cover::Cover;
use crate::windows::view_panel::Panel;

const LOOSE_GAP: i32 = 4;
const GROWS_MS: f64 = 220.0;
const BACK: usize = 0;
const SHINE: usize = 1;
const CORNER: i32 = 4;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Bar {
    pub rect: Rect,
    pub ear: i32,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Anchor {
    pub thing: Rect,
    pub bar: Option<Bar>,
}

pub struct Popover {
    pub id: u32,
    pub frame: Panel,
    size: (i32, i32),
    growing: Growing,
}

#[derive(Debug, Clone)]
struct Growing {
    since: f64,
    whole: i32,
    parts: Vec<Rect>,
}

impl Growing {
    fn of(root: &Node, since: f64) -> Self {
        Self { since, whole: root.rect.h, parts: root.children.iter().map(|part| part.rect).collect() }
    }

    fn shape(&self, root: &mut Node, height: i32, now: f64) -> i32 {
        let shown = Easing::default().apply(((now - self.since) * 1000.0 / GROWS_MS).clamp(0.0, 1.0));
        let hidden = (f64::from(height) * (1.0 - shown)).round() as i32;
        let last = self.parts.len().saturating_sub(1);
        for (index, (part, whole)) in root.children.iter_mut().zip(&self.parts).enumerate() {
            match index {
                SHINE => {}
                _ if index == BACK || index == last => part.rect.h = whole.h - hidden,
                _ => part.rect.y = whole.y - hidden,
            }
        }
        if let Some(inside) = root.children.last_mut() {
            (inside.clipping, inside.blend) = (true, shown as f32);
        }
        root.rect.h = self.whole - hidden;
        hidden
    }
}

fn joined_to(bar: Bar, thing: Rect, (width, height): (i32, i32)) -> Option<(Joint, i32)> {
    let Bar { rect, ear } = bar;
    let (first, last) = (rect.x + ear + CURVE + CORNER, rect.x + rect.w - width - CURVE - CORNER);
    if rect.y < height || last < rect.x {
        return None;
    }
    let left = thing.x + (thing.w - width) / 2;
    if left >= first || (thing.x + thing.w > rect.x + width && first <= last) {
        return Some((Joint::Joined, left.max(first).min(last) - CURVE));
    }
    Some((Joint::Flush, rect.x))
}

fn place(anchor: Anchor, size: (i32, i32), screen: (i32, i32)) -> (Joint, (i32, i32)) {
    let Anchor { thing, bar } = anchor;
    if let Some((bar, (joint, left))) = bar.and_then(|bar| Some((bar, joined_to(bar, thing, size)?))) {
        return (joint, (left, bar.rect.y - size.1));
    }
    let around = bar.map_or(thing, |bar| bar.rect);
    let above = around.y - size.1 - LOOSE_GAP;
    let top = if above >= 0 { above } else { around.y + around.h + LOOSE_GAP };
    (Joint::Loose, ((thing.x + (thing.w - size.0) / 2).min(screen.0 - size.0).max(0), top))
}

pub fn hanging(widgets: &[Widget]) -> Option<Hanging<'_>> {
    widgets.iter().enumerate().find_map(|(at, widget)| match &widget.kind {
        Kind::Popup(inside) => Some(Hanging { id: widget.id, from: at.checked_sub(1).map(|before| widgets[before].id), inside }),
        kind => hanging(kind.inside()),
    })
}

fn drop_popups(widgets: &mut Vec<Widget>) {
    widgets.retain(|widget| !matches!(widget.kind, Kind::Popup(_)));
    widgets.iter_mut().filter_map(|widget| widget.kind.inside_mut()).for_each(drop_popups);
}

pub fn without_popups(widgets: &[Widget]) -> Cow<'_, [Widget]> {
    if hanging(widgets).is_none() {
        return Cow::Borrowed(widgets);
    }
    let mut left = widgets.to_vec();
    drop_popups(&mut left);
    Cow::Owned(left)
}

impl Popover {
    pub fn of(ctx: &mut Ctx, plugin: &Cover, board: &Board, anchor: Anchor, before: Option<Self>) -> Option<Self> {
        let id = board.hanging()?.id;
        let since = before.filter(|before| before.id == id).map_or(ctx.time(), |before| before.growing.since);
        let loose = board.hanging_popup(ctx, plugin, None)?.rect;
        let size = (loose.w, loose.h);
        let (joint, origin) = place(anchor, size, ctx.state.screen.size());
        let mut root = board.hanging_popup(ctx, plugin, Some((size, joint)))?;
        if let Some(held) = root.children.last_mut().and_then(|inside| inside.children.first_mut()) {
            held.params |= PARENT_CONTEXT;
        }
        let growing = Growing::of(&root, since);
        let frame = Panel::of(ctx, Window::new(root).in_context(Context::Popups)).anchored();
        let mut popover = Self { id, frame: frame.at(origin), size, growing };
        let (x, y) = ctx.state.ui.mouse;
        popover.frame.window.hover(x, y, false);
        Some(popover)
    }

    pub fn follow(&mut self, anchor: Anchor, screen: (i32, i32), now: f64) {
        let (_, (left, top)) = place(anchor, self.size, screen);
        let hidden = self.growing.shape(&mut self.frame.window.root, self.size.1, now);
        self.frame.window.origin = (left, if top < anchor.thing.y { top + hidden } else { top });
    }

    pub fn path_at(&self, ctx: &Ctx, (x, y): (i32, i32)) -> Option<Vec<String>> {
        let window = &self.frame.window;
        (window.accepts(&ctx.state.ui, x, y) && !window.is_disabled_at(x, y)).then(|| window.hit(x, y)).flatten()
    }

    pub fn draw(&mut self, ctx: &mut Ctx, frame: &mut Frame, pictures: &[(&str, &[Quad])]) {
        self.frame.draw(ctx, frame, pictures);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const SCREEN: (i32, i32) = (1000, 600);
    const BAR: Rect = Rect { x: 200, y: 500, w: 460, h: 52 };

    const SIZE: (i32, i32) = (160, 200);

    fn over(thing: i32, ear: i32) -> (Joint, (i32, i32)) {
        place(Anchor { thing: Rect::new(thing, 506, 40, 40), bar: Some(Bar { rect: BAR, ear }) }, SIZE, SCREEN)
    }

    #[test]
    fn it_grows_from_the_bar_over_its_slot_and_never_leaves_it() {
        assert_eq!(over(400, 100), (Joint::Joined, (340 - CURVE, 300)));
        assert_eq!(over(610, 100), (Joint::Joined, (660 - 160 - CORNER - 2 * CURVE, 300)));
    }

    #[test]
    fn it_covers_the_tab_of_the_bar_whole_or_stays_beside_it() {
        assert_eq!(over(240, 100), (Joint::Flush, (200, 300)));
        assert_eq!(over(330, 100), (Joint::Joined, (300 + CORNER, 300)));
        assert_eq!(over(300, 0), (Joint::Joined, (240 - CURVE, 300)));
    }

    #[test]
    fn without_room_above_it_goes_loose_below() {
        let bar = Bar { rect: Rect { y: 60, ..BAR }, ear: 0 };
        let high = Anchor { thing: Rect::new(400, 66, 40, 40), bar: Some(bar) };
        assert_eq!(place(high, SIZE, SCREEN), (Joint::Loose, (340, 116)));
        let button = Anchor { thing: Rect::new(980, 300, 20, 20), bar: None };
        assert_eq!(place(button, SIZE, SCREEN), (Joint::Loose, (840, 96)), "it stays in the screen");
    }

    #[test]
    fn it_grows_from_its_foot_with_the_joint_below() {
        let part = |y, h| Node { rect: Rect::new(0, y, 160, h), ..Node::default() };
        let mut root = Node { children: vec![part(0, 206), part(1, 1), part(200, 6), part(0, 200)], ..part(0, 206) };
        let growing = Growing::of(&root, 1.0);
        assert_eq!(growing.shape(&mut root, 200, 1.0), 200);
        assert_eq!((root.rect.h, root.children[2].rect.y, root.children[3].rect.h), (6, 0, 0));
        let hidden = growing.shape(&mut root, 200, 1.05);
        assert!((1..200).contains(&hidden) && root.children[0].rect.h == 206 - hidden);
        assert_eq!(growing.shape(&mut root, 200, 2.0), 0);
        assert_eq!((root.rect.h, root.children[2].rect.y, root.children[3].rect.h), (206, 200, 200));
    }

    #[test]
    fn a_popup_hangs_from_what_is_before_it_and_takes_no_place() {
        let text = |id| Widget::new(id, Kind::Separator);
        let popup = Widget::new(3, Kind::Popup(vec![text(4)]));
        let widgets = [text(1), Widget::new(5, Kind::Row(vec![text(2), popup]))];
        let found = hanging(&widgets).expect("the popup");
        assert_eq!((found.id, found.from, found.inside.len()), (3, Some(2), 1));
        assert_eq!(*without_popups(&widgets), [text(1), Widget::new(5, Kind::Row(vec![text(2)]))]);
    }
}
