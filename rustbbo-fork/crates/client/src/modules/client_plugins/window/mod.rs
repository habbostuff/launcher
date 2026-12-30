mod board;
mod elements;
mod embedded;
mod folding;
mod letters;
mod markup;
mod measures;
mod names;
mod page;
mod palette;
mod pictures;
mod popover;
mod question;
mod seat;
mod shares;
mod slot;
mod stretching;
mod strip;
mod style;
mod tabs;
mod tidy;

use plugins::actions::{Argument, Panel as Side, Place};
use plugins::ui::{Change, Touch, Widget};
use plugins::windows::Page;
use ui::skin::Rect;
use ui::window::{Context, Window, WindowId};

use self::board::Board;
pub use self::board::Outcome;
pub use self::embedded::Embedded;
use self::folding::Folding;
use self::names::Name;
use self::popover::{Anchor, Bar, Popover};
use self::stretching::Stretching;
pub use self::markup::FRAME;
pub use self::pictures::{Painter, Subject, avatar_size};
pub use self::question::{Answer, Asker, Purpose, Writes};
pub use self::tidy::{shorten, tidy, touch_pictures};
use super::cover::Cover;
use super::running::Running;
use crate::host::{Ctx, Event, Frame};
use crate::windows::WindowPainter;
use crate::windows::view_panel::{Panel, is_close};

const SCREEN_MARGIN: i32 = 60;
const LEAST: (i32, i32) = (180, 90);
const LEAST_ROOM: i32 = 60;
const FRAME_HEIGHT: i32 = 60;
const CARD_WIDTH: i32 = 190;
const INLAY_WIDTH: i32 = 170;
const SECTION_FRAME: i32 = 42;
const SETTINGS_WIDTH: i32 = 380;
const ABOVE_GAP: i32 = 5;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Home {
    Side,
    Stand(Side),
    Page(Page),
    Bottom,
}

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct StripPlace {
    pub corner: Option<(i32, i32)>,
    pub is_folded: bool,
}

impl StripPlace {
    pub fn read(saved: Rect) -> Self {
        Self { corner: (saved.h == 0).then_some((saved.x, saved.y)), is_folded: saved.w != 0 }
    }

    pub fn saved(self) -> Rect {
        let (x, y) = self.corner.unwrap_or_default();
        Rect::new(x, y, self.is_folded.into(), self.corner.is_none().into())
    }
}

pub enum Step {
    Nothing,
    Close,
    Did(Outcome),
}

pub struct PluginWindow {
    pub plugin: String,
    pub action: usize,
    pub given: Argument,
    pub home: Option<Home>,
    pub is_hidden: bool,
    title: String,
    size: (i32, i32),
    is_resizable: bool,
    screen: (i32, i32),
    board: Board,
    frame: Panel,
    above: Option<Window>,
    popover: Option<Popover>,
    left: Option<Touch>,
    grab: Option<(i32, i32)>,
    pub strip: StripPlace,
    unfolded: i32,
    is_stale: bool,
    folding: Option<Folding>,
    stretching: Option<Stretching>,
}

pub struct Shape {
    pub title: String,
    pub size: (i32, i32),
    pub is_resizable: bool,
}

fn shape(plugin: &Running, action: usize) -> Option<Shape> {
    plugin.action(action)?.places.iter().find_map(|place| match place {
        Place::Window { title, width, height, is_resizable } => Some(Shape {
            title: plugin.cover().phrases().say(title),
            size: ((*width as i32).max(LEAST.0), *height as i32),
            is_resizable: *is_resizable,
        }),
        Place::Settings => Some(Shape { title: plugin.cover().name().to_owned(), size: (SETTINGS_WIDTH, 0), is_resizable: false }),
        Place::Tab { label, .. } => {
            Some(Shape { title: plugin.cover().phrases().say(label), size: (SETTINGS_WIDTH, 0), is_resizable: false })
        }
        _ => None,
    })
}

fn room(ctx: &Ctx) -> (i32, i32) {
    let (width, height) = ctx.state.screen.size();
    (width - 2, (height - SCREEN_MARGIN).max(LEAST_ROOM + FRAME_HEIGHT))
}

impl PluginWindow {
    pub fn open(ctx: &mut Ctx, plugin: &Running, action: usize, widgets: Vec<Widget>, at: Option<Rect>) -> Option<Self> {
        Self::shaped(ctx, plugin.cover(), (action, shape(plugin, action)?), widgets, at)
    }

    fn blank(ctx: &mut Ctx, plugin: &Cover, action: usize, Shape { title, size, is_resizable }: Shape) -> Self {
        Self {
            plugin: plugin.about().id.clone(),
            action,
            given: Argument::Nothing,
            home: None,
            is_hidden: false,
            title,
            size,
            is_resizable,
            screen: ctx.state.screen.size(),
            board: Board::new(),
            frame: Panel::of(ctx, Window::new(ui::layout::Node::default())),
            above: None,
            popover: None,
            left: None,
            grab: None,
            strip: StripPlace::default(),
            unfolded: 0,
            is_stale: false,
            folding: None,
            stretching: None,
        }
    }

    pub fn shaped(ctx: &mut Ctx, plugin: &Cover, (action, shape): (usize, Shape), widgets: Vec<Widget>, at: Option<Rect>) -> Option<Self> {
        let Shape { title, mut size, is_resizable } = shape;
        if let Some(at) = at.filter(|_| is_resizable) {
            size = (at.w.max(LEAST.0), at.h.max(LEAST.1));
        }
        let mut window = Self::blank(ctx, plugin, action, Shape { title, size, is_resizable });
        window.board.fill(ctx, plugin, widgets);
        let root = window.compose(ctx, plugin)?;
        let panel = Panel::of(ctx, Window::new(root));
        window.frame = match at {
            Some(at) => panel.at((at.x, at.y)),
            None => panel.centred(),
        };
        window.frame.window.set_scalable(is_resizable);
        window.frame.settle(ctx.state);
        window.hang(ctx, plugin);
        Some(window)
    }

    pub fn card(
        ctx: &mut Ctx,
        plugin: &Cover,
        action: usize,
        (title, home): (String, Home),
        given: Argument,
        widgets: Vec<Widget>,
    ) -> Option<Self> {
        let shape = Shape { title, size: (CARD_WIDTH, 0), is_resizable: false };
        let mut card = Self { given, home: Some(home), is_hidden: true, ..Self::blank(ctx, plugin, action, shape) };
        card.board.fill(ctx, plugin, widgets);
        let root = card.compose(ctx, plugin)?;
        card.frame = Panel::of(ctx, Window::new(root).in_context(Context::Widgets)).anchored();
        card.unfolded = card.size().0;
        card.leave_the_corner_empty();
        card.title_above(ctx, plugin);
        card.hang(ctx, plugin);
        Some(card)
    }

    fn bar_width(&self) -> Option<i32> {
        self.frame.window.root.find(strip::BAR).map(|bar| bar.rect.w)
    }

    fn above_the_bar(&self) -> i32 {
        self.frame.window.root.find(strip::BAR).map_or(0, |bar| bar.rect.y)
    }

    fn leave_the_corner_empty(&mut self) {
        let ear = self.frame.window.root.find(strip::EAR).map(|ear| ear.rect.w);
        self.frame.window.empty_corner = ear.map(|across| (across, self.above_the_bar()));
    }

    pub fn settle_strip(&mut self, place: StripPlace) {
        self.is_stale = self.strip.is_folded != place.is_folded;
        self.strip = place;
    }

    fn fold(&mut self, now: f64) {
        let was_folded = self.strip.is_folded;
        self.strip.is_folded = !was_folded;
        let folded = self.folding.as_ref().map_or(f64::from(u8::from(was_folded)), Folding::folded);
        self.folding = Some(if was_folded { Folding::opening(folded, now) } else { Folding::closing(folded, now) });
        self.is_stale = true;
    }

    pub fn follow_fold(&mut self, now: f64) {
        if let Some(stretching) = &mut self.stretching {
            let is_over = stretching.advance(now);
            if let Some(strip) = self.frame.window.root.find_mut(markup::FRAME) {
                stretching.shape(strip);
            }
            self.stretching.take_if(|_| is_over);
        }
        let Some(folding) = &mut self.folding else { return };
        let is_over = folding.advance(now);
        if let Some(strip) = self.frame.window.root.find_mut(markup::FRAME) {
            folding.shape(strip);
        }
        self.leave_the_corner_empty();
        if is_over {
            self.folding = None;
            self.is_stale = self.strip.is_folded;
        }
    }

    pub fn strip_origin(&self, middle: i32, bottom: i32, screen: (i32, i32)) -> (i32, i32) {
        let (width, height) = self.size();
        let (left, bottom) = self.strip.corner.unwrap_or((middle - self.unfolded / 2, bottom));
        (left.min(screen.0 - width).max(0), (bottom.min(screen.1) - height).max(0))
    }

    pub fn size(&self) -> (i32, i32) {
        let rect = self.frame.window.root.rect;
        (rect.w, rect.h)
    }

    pub fn id(&self) -> WindowId {
        self.frame.window.id()
    }

    pub fn fit(&mut self, ctx: &mut Ctx, plugin: &Cover, size: (i32, i32)) {
        if self.size != size {
            self.size = size;
            self.rebuild(ctx, plugin);
        }
    }

    fn section(&self, ctx: &mut Ctx, plugin: &Cover) -> Option<ui::layout::Node> {
        let (width, most) = self.size;
        let whole = self.board.section(ctx, plugin, &self.title, (width, None))?;
        if most == 0 || whole.rect.h <= most {
            return Some(whole);
        }
        self.board.section(ctx, plugin, &self.title, (width, Some((most - SECTION_FRAME).max(LEAST_ROOM))))
    }

    pub fn put(&mut self, origin: (i32, i32)) {
        self.frame.window.origin = origin;
        self.is_hidden = false;
    }

    fn compose(&self, ctx: &mut Ctx, plugin: &Cover) -> Option<ui::layout::Node> {
        match self.home {
            Some(Home::Side) => return self.board.card(ctx, plugin, &self.title, CARD_WIDTH),
            Some(Home::Stand(_)) => return self.board.inlay(ctx, plugin, &self.title, INLAY_WIDTH),
            Some(Home::Page(_)) => return self.section(ctx, plugin),
            Some(Home::Bottom) if self.strip.is_folded && self.folding.is_none() => return self.board.folded(ctx, plugin, &self.title),
            Some(Home::Bottom) => return self.board.strip(ctx, plugin),
            None => {}
        }
        let (width, height) = room(ctx);
        let width = self.size.0.min(width);
        if self.size.1 > 0 {
            let inside = (self.size.1.min(height) - FRAME_HEIGHT).max(LEAST_ROOM);
            return self.board.frame(ctx, plugin, &self.title, (width, Some(inside)));
        }
        let root = self.board.frame(ctx, plugin, &self.title, (width, None))?;
        if root.rect.h <= height {
            return Some(root);
        }
        self.board.frame(ctx, plugin, &self.title, (width, Some(height - FRAME_HEIGHT)))
    }

    pub fn raise(&mut self, ctx: &mut Ctx) {
        ctx.state.ui.activate(self.frame.window.id());
    }

    pub fn leave(&self, ctx: &mut Ctx) {
        self.board.leave(ctx);
    }

    pub fn place(&self) -> Rect {
        let (x, y) = self.frame.window.origin;
        Rect::new(x, y, self.size.0, self.size.1)
    }

    pub fn show(&mut self, ctx: &mut Ctx, plugin: &Cover, widgets: Vec<Widget>) {
        if !self.board.shows(&widgets) {
            self.board.fill(ctx, plugin, widgets);
            self.rebuild(ctx, plugin);
        }
        self.board.agree(ctx);
    }

    fn rebuild(&mut self, ctx: &mut Ctx, plugin: &Cover) {
        let before = self.bar_width();
        let Some(mut root) = self.compose(ctx, plugin) else { return };
        let mut old = std::mem::take(&mut self.frame.window.root).into_node();
        Board::keep_scroll(&mut old, &mut root, &self.board);
        self.frame.window.replace_root(root);
        self.frame.window.set_scalable(self.is_resizable);
        self.frame.resettle();
        self.leave_the_corner_empty();
        self.stretching = None;
        let widths = before.zip(self.bar_width()).filter(|(before, now)| before != now && self.folding.is_none() && !self.strip.is_folded);
        if let Some(widths) = widths
            && let Some(strip) = self.frame.window.root.find_mut(markup::FRAME)
        {
            let stretching = Stretching::new(widths, strip, ctx.time());
            stretching.shape(strip);
            self.stretching = Some(stretching);
        }
        if let Some(folding) = &mut self.folding
            && let Some(strip) = self.frame.window.root.find_mut(markup::FRAME)
        {
            folding.measure(strip);
            folding.shape(strip);
        }
        let (x, y) = ctx.state.ui.mouse;
        self.frame.window.hover(x, y, false);
        self.title_above(ctx, plugin);
        self.hang(ctx, plugin);
    }

    fn anchor(&self) -> Option<Anchor> {
        let from = self.board.hanging()?.from;
        let window = &self.frame.window;
        let (x, y) = window.origin;
        let whole = Rect::new(x, y, window.root.rect.w, window.root.rect.h);
        let ear = window.empty_corner.map_or(0, |(across, _)| across);
        let bar = window.rect_of(strip::BAR).filter(|_| self.home == Some(Home::Bottom)).map(|rect| Bar { rect, ear });
        let thing = from.and_then(|id| window.rect_of(&Name::Widget(id).to_string())).unwrap_or(whole);
        Some(Anchor { thing, bar })
    }

    fn hang(&mut self, ctx: &mut Ctx, plugin: &Cover) {
        let anchor = self.anchor().filter(|_| !self.strip.is_folded);
        let before = self.popover.take();
        self.popover = anchor.and_then(|anchor| Popover::of(ctx, plugin, &self.board, anchor, before));
    }

    fn follow_popover(&mut self, ctx: &mut Ctx, event: &Event) -> Option<Step> {
        let popover = self.popover.as_mut().filter(|_| !self.board.has_popup())?;
        let left = Touch { id: popover.id, change: Change::Clicked };
        match *event {
            Event::Hover { x, y } => popover.frame.window.hover(x as i32, y as i32, false),
            Event::Press { x, y } => match popover.path_at(ctx, (x as i32, y as i32)) {
                Some(path) => return Some(self.board.press(&popover.frame.window, &path, x as i32).map_or(Step::Nothing, Step::Did)),
                None if !popover.frame.window.contains(x as i32, y as i32) => self.left = Some(left),
                None => {}
            },
            Event::Click { x, y } => {
                let path = popover.path_at(ctx, (x as i32, y as i32))?;
                return Some(self.board.click(ctx, &popover.frame.window, &path).map_or(Step::Nothing, Step::Did));
            }
            Event::RightClick { x, y } if !popover.frame.window.contains(x as i32, y as i32) => {
                let slot = self.board.right_click_slot(self.path_at(ctx, x as i32, y as i32).as_deref());
                return Some(Step::Did(slot.unwrap_or(Outcome::Touched(left))));
            }
            _ => {}
        }
        None
    }

    fn title_above(&mut self, ctx: &mut Ctx, plugin: &Cover) {
        if self.home == Some(Home::Bottom) {
            let title = self.board.title_above(ctx, plugin);
            self.above = title.map(|root| Window::new(root).in_context(Context::Widgets));
        }
    }

    fn path_at(&self, ctx: &Ctx, x: i32, y: i32) -> Option<Vec<String>> {
        let window = &self.frame.window;
        window.accepts(&ctx.state.ui, x, y).then(|| window.hit(x, y)).flatten()
    }

    fn follow_slots(&mut self, ctx: &mut Ctx, event: &Event) -> Option<Outcome> {
        match *event {
            Event::Press { x, y } => {
                let at = (x as i32, y as i32);
                let path = self.path_at(ctx, at.0, at.1);
                if path.as_ref().is_some_and(|path| path.iter().any(|name| name == strip::GRIP)) {
                    let (left, top) = self.frame.window.origin;
                    self.grab = Some((at.0 - left, at.1 - top - self.size().1));
                }
                self.board.press_slot(ctx, path.as_deref(), at);
                None
            }
            Event::Hover { x, y } => {
                let at = (x as i32, y as i32);
                if let Some((left, bottom)) = self.grab {
                    self.strip.corner = Some((at.0 - left, at.1 - bottom));
                }
                let path = self.path_at(ctx, at.0, at.1);
                self.board.hover_slot(ctx, path.as_deref(), at);
                if self.frame.window.contains(at.0, at.1) { None } else { self.board.pull_out() }
            }
            Event::RightClick { x, y } => self.board.right_click_slot(self.path_at(ctx, x as i32, y as i32).as_deref()),
            Event::Release { x, y } => {
                self.grab = None;
                if self.board.drops_in_the_room(ctx, (x, y)) {
                    ctx.emit(Event::Click { x, y });
                }
                let path = self.path_at(ctx, x as i32, y as i32);
                self.board.release_slot(ctx, path.as_deref())
            }
            _ => None,
        }
    }

    pub fn typed(&mut self, ctx: &Ctx) -> Option<Outcome> {
        self.left.take().or_else(|| self.board.typed(ctx)).map(Outcome::Touched)
    }

    pub fn event(&mut self, ctx: &mut Ctx, event: &Event) -> Step {
        let had_popup = self.board.has_popup() && matches!(event, Event::Click { .. } | Event::Wheel { .. });
        if let Some(step) = self.follow_popover(ctx, event) {
            return step;
        }
        if let Some(outcome) = self.follow_slots(ctx, event) {
            return Step::Did(outcome);
        }
        let followed = self.board.follow(ctx, event);
        if let Some(outcome) = followed {
            return Step::Did(outcome);
        }
        if had_popup {
            return Step::Nothing;
        }
        if let Event::Press { x, y } = *event {
            let (x, y) = (x as i32, y as i32);
            let window = &self.frame.window;
            if window.accepts(&ctx.state.ui, x, y)
                && let Some(path) = window.hit(x, y)
                && let Some(outcome) = self.board.press(window, &path, x)
            {
                return Step::Did(outcome);
            }
        }
        let Some(path) = self.frame.clicked(&ctx.state.ui, event) else { return Step::Nothing };
        if is_close(&path) {
            return Step::Close;
        }
        if path.iter().any(|name| name == strip::FOLD) {
            self.fold(ctx.time());
            return Step::Nothing;
        }
        self.board.click(ctx, &self.frame.window, &path).map_or(Step::Nothing, Step::Did)
    }

    pub fn draw(&mut self, ctx: &mut Ctx, frame: &mut Frame, plugin: &Cover) {
        if self.is_hidden {
            return;
        }
        let screen = ctx.state.screen.size();
        let is_stale = std::mem::take(&mut self.is_stale);
        if std::mem::replace(&mut self.screen, screen) != screen || is_stale {
            self.rebuild(ctx, plugin);
        }
        if let Some((width, height)) = self.frame.window.take_resize() {
            let before = if self.size.1 > 0 { self.size.1 } else { self.frame.window.root.rect.h - height };
            self.size = ((self.size.0 + width).max(LEAST.0), (before + height).max(LEAST.1));
            self.rebuild(ctx, plugin);
        }
        let anchor = self.anchor();
        let turns_field = self.board.turns_field(ctx);
        let roots = [Some(&mut self.frame), self.popover.as_mut().map(|popover| &mut popover.frame)];
        for root in roots.into_iter().flatten().filter_map(|frame| frame.window.root.find_mut(markup::FRAME)) {
            if turns_field {
                self.board.write_fields(ctx, root);
            }
            self.board.paint_slots(root);
            self.board.paint_quiet_fields(ctx, root);
        }
        let pictures = self.board.paint(ctx, plugin);
        self.frame.draw(ctx, frame, &pictures);
        if let Some((popover, anchor)) = self.popover.as_mut().zip(anchor) {
            popover.follow(anchor, screen, ctx.time());
            popover.draw(ctx, frame, &pictures);
        }
        self.draw_above(ctx, frame);
        self.board.draw_popup(ctx, frame);
        let pulled = self.board.pulled(ctx.state.ui.mouse);
        if !pulled.is_empty() {
            let start = frame.overlay.quads.len();
            frame.overlay.quads.extend(pulled);
            ctx.state.ui.float(start..frame.overlay.quads.len());
        }
    }

    fn draw_above(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        let ((left, top), width) = (self.frame.window.origin, self.size().0);
        let top = top + self.above_the_bar();
        let after_the_ear = self.frame.window.empty_corner.map_or(0, |(across, _)| left + across + ABOVE_GAP);
        let state = &mut *ctx.state;
        let (Some(above), Some(boot)) = (&mut self.above, state.boot.as_ref()) else { return };
        let size = above.root.rect;
        above.origin = ((left + (width - size.w) / 2).max(after_the_ear), top - size.h - ABOVE_GAP);
        WindowPainter::new(&boot.content.ui, &mut state.assets, &mut state.text, &mut frame.overlay).passive(above, &mut state.ui);
    }
}
