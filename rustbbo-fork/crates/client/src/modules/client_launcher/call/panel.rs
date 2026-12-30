use avatar::figure::FigureEntry;
use render::{Clip, Quad};
use ui::layout::{Node, TOOL_TIP_CAPTION};
use ui::skin::Rect;

use super::faces::{Portraits, figure_of};
use super::motion;
use super::room::Person;
use super::sheet::{Button, Row, Shape, Sheet, Sign};
use crate::host::{Ctx, Event, Frame, State};
use crate::widgets::slider;
use crate::windows::view_panel::{Layer, Panel, has, template};

const VIEW: &str = "call_panel";
const PARTS: &str = "call_parts";
const ROW: &str = "call_row";
const FRAME: &str = "call_frame";
const TITLE: &str = "call_title";
const LINE: &str = "call_line";
const HEADS: &str = "call_heads";
const LABEL: &str = "call_label";
const SQUARE: &str = "call_square";
const SQUARE_PICTURE: &str = "call_square_picture";
const FOLD: &str = "call_fold";
const FOLD_PICTURE: &str = "call_fold_picture";
const ROWS: &str = "call_rows";
const THUMB: &str = "call_thumb";
const NOBODY: &str = "call_nobody";
const ACTIONS: &str = "call_actions";
const SOUND: &str = "call_sound";
const SOUND_PICTURE: &str = "call_sound_picture";
const VOLUME: &str = "call_volume";
const CHOOSE: &str = "call_choose";
const LEAVE: &str = "call_leave";
const ROW_LIGHT: &str = "row_light";
const ROW_HEAD: &str = "row_head";
const ROW_NAME: &str = "row_name";
const ROW_SIGN: &str = "row_sign";
const ROW_MOTION: &str = "row_motion";
const PERSON: &str = "person_";

const LEFT: i32 = 4;
const WIDTH: i32 = 214;
const LABEL_HEIGHT: i32 = 29;
const FOLDED_HEIGHT: i32 = 33;
const ROWS_TOP: i32 = 33;
const ROWS_WIDTH: i32 = 200;
const ROWS_MOST: i32 = 132;
const ROW_HEIGHT: i32 = 22;
const GAP: i32 = 4;
const BELOW_ROWS: i32 = 31;
const TITLE_TOP: i32 = 1;
const TITLE_TOP_ALONE: i32 = 5;
const TITLE_LEFT: i32 = 33;
const TITLE_WIDTH: i32 = 154;
const TITLE_WIDTH_ALONE: i32 = 170;
const HEADS_LEFT: i32 = 118;
const HEADS_ROOM: i32 = 88;
const HEAD_STEP: i32 = 22;
const HEAD_SIZE: i32 = 20;
/// A row counts as seen when most of it is.
const SEEN_ABOVE: i32 = 8;
const SEEN_BELOW: i32 = 14;
const DIM: f32 = 0.55;
const TITLE_COLOR: &str = "0xfefefe";
const QUIET_COLOR: &str = "0xd1d1d0";
const TALKING_COLOR: &str = "0x7fdcff";
const THUMB_COLOR: u32 = 0xD1_D1D0;
const THUMB_ALPHA: u8 = 130;
const THUMB_WIDTH: i32 = 3;
const THUMB_LEAST: i32 = 16;
const CHOOSE_COLOR: u32 = 0x4D_965A;
const CHOOSE_PRESSED: u32 = 0x3E_7849;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Touch {
    Enter,
    Microphone,
    Fold,
    Sound,
    Choose,
    Leave,
    Row(usize),
    Volume(u8),
    VolumeLeft,
}

impl Touch {
    fn of(path: &[String]) -> Option<Self> {
        if let Some(row) = path.iter().find_map(|name| name.strip_prefix(PERSON)?.parse().ok()) {
            return Some(Self::Row(row));
        }
        let places = [
            (LABEL, Self::Enter),
            (SQUARE, Self::Microphone),
            (FOLD, Self::Fold),
            (SOUND, Self::Sound),
            (CHOOSE, Self::Choose),
            (LEAVE, Self::Leave),
        ];
        places.into_iter().find(|(name, _)| has(path, name)).map(|(_, touch)| touch)
    }
}

struct Shown {
    head: String,
    motion: String,
    figure: Vec<FigureEntry>,
    sign: Sign,
    face: Vec<Quad>,
    moves: Vec<Quad>,
}

pub struct CallPanel {
    panel: Panel,
    row: Node,
    portraits: Portraits,
    rows: Vec<Shown>,
    heads: Vec<Vec<FigureEntry>>,
    faces: Vec<Quad>,
    thumb: Vec<Quad>,
    lit: Option<usize>,
    is_sliding: bool,
    is_choosing: bool,
}

/// The part of a slot that the list does not cut, in the coordinates of the slot.
fn uncut(list: Rect, slot: Rect) -> Option<Clip> {
    let seen = list.intersect(slot);
    let clip = Clip::Rect { x: (seen.x - slot.x) as f32, y: (seen.y - slot.y) as f32, w: seen.w as f32, h: seen.h as f32 };
    (seen.w > 0 && seen.h > 0).then_some(clip)
}

fn list_height(rows: usize) -> i32 {
    (rows as i32 * ROW_HEIGHT).clamp(ROW_HEIGHT, ROWS_MOST)
}

/// Where the thin mark beside the list starts and how tall it is.
fn thumb(rows: usize, scroll: i32) -> Option<(i32, i32)> {
    let (list, all) = (list_height(rows), rows as i32 * ROW_HEIGHT);
    let hidden = all - list;
    if hidden <= 0 {
        return None;
    }
    let height = (list * list / all).max(THUMB_LEAST);
    Some(((list - height) * scroll.clamp(0, hidden) / hidden, height))
}

fn row_node(template: &Node, index: usize, row: &Row) -> Node {
    let mut node = template.clone();
    node.name = format!("{PERSON}{index}").into();
    match &row.tip {
        Some(tip) => node.vars.insert(TOOL_TIP_CAPTION.into(), tip.as_str().into()),
        None => node.vars.insert("interactive_cursor_disabled".into(), "true".into()),
    };
    if let Some(name) = node.find_mut(ROW_NAME) {
        name.caption.clone_from(&row.person.nick);
        if row.sign == Sign::Talking {
            name.vars.insert("text_color".into(), TALKING_COLOR.into());
            name.vars.insert("bold".into(), "true".into());
        }
        if row.sign == Sign::Silenced {
            name.vars.insert("text_color".into(), QUIET_COLOR.into());
        }
        if row.sign.is_dim() {
            name.blend = DIM;
        }
    }
    if let Some((sign, picture)) = node.find_mut(ROW_SIGN).zip(row.sign.picture()) {
        sign.visible = true;
        sign.vars.insert("asset_uri".into(), picture.into());
    }
    if let Some(motion) = node.find_mut(ROW_MOTION) {
        motion.visible = matches!(row.sign, Sign::Talking | Sign::Calling);
        motion.name = motion_name(index).into();
    }
    if let Some(head) = node.find_mut(ROW_HEAD) {
        head.name = head_name(index).into();
    }
    node.resize(ROWS_WIDTH, ROW_HEIGHT);
    node
}

fn head_name(index: usize) -> String {
    format!("head_{index}")
}

fn motion_name(index: usize) -> String {
    format!("motion_{index}")
}

impl CallPanel {
    pub fn open(ctx: &mut Ctx) -> Option<Self> {
        let row = template(ctx.state, PARTS)?.find(ROW)?.clone();
        let panel = Panel::open(ctx, VIEW, Layer::Window)?.measured().anchored();
        Some(Self {
            panel,
            row,
            portraits: Portraits::default(),
            rows: Vec::new(),
            heads: Vec::new(),
            faces: Vec::new(),
            thumb: Vec::new(),
            lit: None,
            is_sliding: false,
            is_choosing: false,
        })
    }

    pub fn scroll(&self) -> i32 {
        self.panel.window.root.find(ROWS).map_or(0, |list| list.scroll)
    }

    pub fn sees(&self, row: usize) -> bool {
        let top = row as i32 * ROW_HEIGHT - self.scroll();
        (-SEEN_ABOVE..=list_height(self.rows.len()) - SEEN_BELOW).contains(&top)
    }

    pub fn is_sliding(&self) -> bool {
        self.is_sliding
    }

    pub fn event(&mut self, state: &State, event: &Event) -> Option<Touch> {
        let path = self.panel.clicked(&state.ui, event);
        match *event {
            Event::Press { x, y } => {
                let (x, y) = (x as i32, y as i32);
                let window = &self.panel.window;
                self.is_sliding = window.accepts(&state.ui, x, y) && window.hit(x, y).is_some_and(|path| has(&path, VOLUME));
                return self.volume_at(x);
            }
            Event::Hover { x, .. } => {
                self.light(state);
                return self.volume_at(x as i32);
            }
            Event::Release { .. } => return std::mem::take(&mut self.is_sliding).then_some(Touch::VolumeLeft),
            _ => {}
        }
        Touch::of(&path?)
    }

    fn volume_at(&self, x: i32) -> Option<Touch> {
        if !self.is_sliding {
            return None;
        }
        let (track, knob) = self.panel.window.rect_of(slider::TRACK).zip(self.panel.window.rect_of(slider::KNOB))?;
        Some(Touch::Volume((slider::position(track.x, track.w, knob.w, x) * 100.0).round() as u8))
    }

    /// The row under the pointer is lighter, as long as it can be clicked.
    fn light(&mut self, state: &State) {
        let (x, y) = state.ui.mouse;
        let window = &mut self.panel.window;
        let path = if window.accepts(&state.ui, x, y) { window.hit(x, y) } else { None };
        let lit = path.as_deref().and_then(Touch::of).and_then(|touch| match touch {
            Touch::Row(row) => Some(row),
            _ => None,
        });
        if lit == self.lit {
            return;
        }
        for (row, is_lit) in [(self.lit, false), (lit, true)] {
            let Some(row) = row else { continue };
            if let Some(node) = window.node_mut(&format!("{PERSON}{row}")) {
                let is_lit = is_lit && node.var(TOOL_TIP_CAPTION).is_some();
                if let Some(light) = node.find_mut(ROW_LIGHT) {
                    light.visible = is_lit;
                }
            }
        }
        self.lit = lit;
    }

    fn button(&mut self, name: &str, picture: &str, button: Button) {
        self.panel.image(picture, button.picture);
        if let Some(node) = self.panel.window.node_mut(name) {
            node.vars.insert(TOOL_TIP_CAPTION.into(), button.tip.into());
        }
    }

    pub fn set_volume(&mut self, volume: u8) {
        if let Some(node) = self.panel.window.node_mut(VOLUME) {
            slider::place(node, f32::from(volume) / 100.0);
        }
    }

    pub fn write(&mut self, state: &State, sheet: &Sheet) {
        let list = list_height(sheet.rows.len());
        let height = match sheet.shape {
            Shape::Label => LABEL_HEIGHT,
            Shape::Folded => FOLDED_HEIGHT,
            Shape::Full => ROWS_TOP + list + BELOW_ROWS,
        };
        let (is_label, is_full) = (sheet.shape == Shape::Label, sheet.shape == Shape::Full);
        self.button(SQUARE, SQUARE_PICTURE, sheet.square);
        self.button(FOLD, FOLD_PICTURE, sheet.fold);
        self.button(SOUND, SOUND_PICTURE, sheet.sound);
        self.set_volume(sheet.volume);

        let window = &mut self.panel.window;
        window.resize(WIDTH, height);
        for (name, is_shown) in [
            (LINE, !is_label),
            (FOLD, !is_label),
            (HEADS, is_label),
            (LABEL, is_label),
            (ROWS, is_full),
            (THUMB, is_full),
            (NOBODY, is_full && sheet.rows.is_empty()),
            (ACTIONS, is_full),
        ] {
            window.show(name, is_shown);
        }
        if let Some(frame) = window.node_mut(FRAME) {
            frame.resize(WIDTH, height);
        }
        if let Some(title) = window.node_mut(TITLE) {
            title.caption.clone_from(&sheet.title);
            title.vars.insert("bold".into(), if sheet.is_quiet { "false" } else { "true" }.into());
            title.vars.insert("text_color".into(), if sheet.is_quiet { QUIET_COLOR } else { TITLE_COLOR }.into());
            title.rect.y = if is_label { TITLE_TOP_ALONE } else { TITLE_TOP };
            title.rect.w = match sheet.heads.len() as i32 {
                0 if is_label => TITLE_WIDTH_ALONE,
                0 => TITLE_WIDTH,
                heads => HEADS_LEFT + HEADS_ROOM - heads * HEAD_STEP - TITLE_LEFT,
            };
        }
        if let Some(actions) = window.node_mut(ACTIONS) {
            actions.rect.y = ROWS_TOP + list + GAP;
        }
        if let Some(choose) = window.node_mut(CHOOSE) {
            choose.color = Some(if sheet.is_choosing { CHOOSE_PRESSED } else { CHOOSE_COLOR });
        }
        if let Some(thumb) = window.node_mut(THUMB) {
            thumb.resize(THUMB_WIDTH, list);
        }
        if let Some(rows) = window.node_mut(ROWS) {
            rows.resize(ROWS_WIDTH, list);
            rows.children = sheet.rows.iter().enumerate().map(|(index, row)| row_node(&self.row, index, row)).collect();
            if self.is_choosing != sheet.is_choosing {
                rows.scroll = 0;
            }
        }
        window.arrange();
        self.is_choosing = sheet.is_choosing;
        self.lit = None;
        self.remember(state, sheet);
        self.light(state);
    }

    fn remember(&mut self, state: &State, sheet: &Sheet) {
        let figure = |person: &Person| figure_of(state, person);
        self.heads = sheet.heads.iter().map(figure).collect();
        let shown = |(index, row): (usize, &Row)| Shown {
            head: head_name(index),
            motion: motion_name(index),
            figure: figure(&row.person),
            sign: row.sign,
            face: Vec::new(),
            moves: Vec::new(),
        };
        self.rows = sheet.rows.iter().enumerate().map(shown).collect();
    }

    pub fn say(&mut self, line: &str) {
        if let Some(node) = self.panel.window.node_mut(LINE).filter(|node| node.caption != line) {
            line.clone_into(&mut node.caption);
        }
    }

    fn paint(&mut self, state: &mut State, now: f64) {
        let white = state.text.white;
        self.faces.clear();
        let left = HEADS_ROOM - self.heads.len() as i32 * HEAD_STEP;
        for (index, figure) in (0..).zip(&self.heads) {
            let face = self.portraits.face(state, figure, |crop| crop.centred_rows(HEAD_SIZE));
            self.faces.extend(face.map(|face| face.translated((left + index * HEAD_STEP) as f32, 0.0)));
        }
        self.thumb.clear();
        if let Some((top, height)) = thumb(self.rows.len(), self.scroll()) {
            self.thumb.push(motion::solid(white, (0, top), (THUMB_WIDTH, height), THUMB_COLOR, THUMB_ALPHA));
        }
        let window = &self.panel.window;
        let Some(list) = window.rect_of(ROWS) else { return };
        for row in &mut self.rows {
            row.face.clear();
            row.moves.clear();
            if let Some(clip) = window.rect_of(&row.head).and_then(|slot| uncut(list, slot)) {
                let face = self.portraits.face(state, &row.figure, |crop| crop.centred_rows(HEAD_SIZE));
                let opacity = if row.sign.is_dim() { DIM } else { 1.0 };
                row.face.extend(face.map(|face| face.opacity(opacity).clip(clip)));
            }
            if let Some(clip) = window.rect_of(&row.motion).and_then(|slot| uncut(list, slot)) {
                match row.sign {
                    Sign::Talking => row.moves.extend(motion::talking(white, now).map(|bar| bar.clip(clip))),
                    Sign::Calling => row.moves.extend(motion::calling(white, now).map(|dot| dot.clip(clip))),
                    _ => {}
                }
            }
        }
    }

    pub fn draw(&mut self, ctx: &mut Ctx, frame: &mut Frame, top: i32) {
        self.panel.window.origin = (LEFT, top);
        let now = ctx.time();
        self.paint(ctx.state, now);
        let mut slots: Vec<(&str, &[Quad])> = Vec::with_capacity(2 + 2 * self.rows.len());
        slots.push((HEADS, &self.faces));
        slots.push((THUMB, &self.thumb));
        for row in &self.rows {
            slots.push((&row.head, &row.face));
            slots.push((&row.motion, &row.moves));
        }
        self.panel.draw(ctx, frame, &slots);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn path(names: &[&str]) -> Vec<String> {
        names.iter().map(|name| (*name).to_owned()).collect()
    }

    #[test]
    fn a_click_tells_what_it_touched() {
        assert_eq!(Touch::of(&path(&["call_panel", "call_rows", "person_3", "head_3"])), Some(Touch::Row(3)));
        assert_eq!(Touch::of(&path(&["call_panel", "call_square", "call_square_picture"])), Some(Touch::Microphone));
        assert_eq!(Touch::of(&path(&["call_panel", "call_label"])), Some(Touch::Enter));
        assert_eq!(Touch::of(&path(&["call_panel", "call_actions", "call_volume"])), None, "the volume is dragged");
        assert_eq!(Touch::of(&path(&["call_panel", "call_frame"])), None);
    }

    #[test]
    fn a_long_list_stops_at_whole_rows_and_a_mark_shows_that_it_goes_on() {
        assert_eq!((list_height(0), list_height(3), list_height(12)), (22, 66, ROWS_MOST));
        assert_eq!(ROWS_MOST % ROW_HEIGHT, 0);
        assert_eq!((thumb(6, 0), thumb(12, 0), thumb(12, 132), thumb(12, 999)), (None, Some((0, 66)), Some((66, 66)), Some((66, 66))));
    }

    #[test]
    fn a_face_is_cut_where_the_list_ends() {
        let list = Rect::new(10, 100, 200, 50);
        let cut = uncut(list, Rect::new(13, 140, 20, 20));
        assert!(matches!(cut, Some(Clip::Rect { x, y, w, h }) if (x, y, w, h) == (0.0, 0.0, 20.0, 10.0)));
        assert!(uncut(list, Rect::new(13, 150, 20, 20)).is_none());
    }
}
