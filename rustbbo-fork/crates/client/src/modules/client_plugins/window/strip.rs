use markup::html::Element;
use plugins::ui::{Kind, Widget};

use super::elements::{element, shape, sized, style, wide};
use super::letters::darken;
use super::markup::{BODY, FRAME, OWNER};
use super::measures::Measures;
use super::slot::SLOT;
use super::style::{CARD_STYLE, STYLE};

pub const GRIP: &str = "plugin_grip";
pub const GROUND: &str = "#bg";
pub const BAR: &str = "plugin_bar";
pub const EAR: &str = "plugin_ear";
pub const FOLD: &str = "plugin_fold";
pub const PADDING: i32 = 6;
const GAP: i32 = 3;
const GRIP_WIDTH: i32 = 14;
const FOLD_WIDTH: i32 = 12;
const ICON: i32 = 20;
const FOLDED_PADDING: i32 = 4;
const DOTS_HEIGHT: i32 = 18;
const MARK: i32 = 8;
pub const FIXED_CELLS: usize = 2;
pub const PILE: i32 = PADDING + GRIP_WIDTH + GAP + FOLD_WIDTH + GAP;
pub const SHINE_INSET: i32 = 4;
pub const FOLDED: (i32, i32) = (GRIP_WIDTH + ICON + FOLD_WIDTH + 2 * (GAP + PADDING), ICON + 2 * FOLDED_PADDING);
const DIVIDER: i32 = 7;
pub const EAR_HEIGHT: i32 = 22;
const EAR_PADDING: i32 = 8;
const EAR_OVERLAP: i32 = PADDING;
pub const CURVE: i32 = 8;
const POPUP_PADDING: i32 = 8;
const TITLE_HEIGHT: i32 = 24;
const TITLE_PADDING: i32 = 20;

const STRIP_STYLE: &str = "
.strip { flex-direction: row; align-items: center; gap: 3px; }
.plate-back { position: absolute; --color: #3a3a3a00; }
.shine { position: absolute; left: 4px; top: 1px; height: 1px; background-color: #5c5c5cff; }
.grip-dot { position: absolute; width: 2px; height: 2px; background-color: #787878ff; }
.fold { width: 12px; align-items: center; justify-content: center; }
.fold-ground { position: absolute; background-color: #3a3a3aff; }
.mark { width: 8px; height: 8px; }
.mark-ink { position: absolute; background-color: #d0d0d0ff; }
.over { position: absolute; }
.fill { position: absolute; background-color: #3a3a3aff; }
.edge-ink { position: absolute; background-color: #0d0d0dff; }
.divider { position: absolute; left: 3px; top: 4px; width: 1px; height: 32px; background-color: #6b6b6bff; }
";

fn line(class: &str) -> Element {
    element("div", class)
}

fn at(element: Element, left: i32, top: i32) -> Element {
    element.with("style", format!("left: {left}px; top: {top}px"))
}

fn plate(size: (i32, i32), inside: Element) -> Element {
    let back = sized(shape("plate", "plate-back skin-3", "4", "0xff0d0d0d", "1"), size);
    let shine = line("shine").with("style", format!("width: {}px", size.0 - 2 * SHINE_INSET));
    sized(line("tight"), size).holding([back, shine, inside])
}

fn placed(class: &str, (left, top, width, height): (i32, i32, i32, i32)) -> Element {
    line(class).with("style", format!("left: {left}px; top: {top}px; width: {width}px; height: {height}px"))
}

fn bar((width, height): (i32, i32), top: i32, inside: Element) -> Element {
    placed("over", (0, top, width, height)).with("id", BAR).holding([plate((width, height), inside)])
}

fn curve_at(row: i32) -> i32 {
    let (radius, down) = (f64::from(CURVE), f64::from(CURVE - row) - 0.5);
    (radius - (radius * radius - down * down).max(0.0).sqrt()).round() as i32
}

#[derive(Clone, Copy, PartialEq)]
enum Way {
    Left,
    Right,
}

fn curve(way: Way, start: i32, bottom: i32) -> impl Iterator<Item = Element> {
    (0..CURVE).flat_map(move |row| {
        let (filled, top) = (curve_at(row), bottom - 1 - row);
        let end = if row == 0 { CURVE } else { curve_at(row - 1).max(filled + 1) };
        let left = |from: i32, to: i32| if way == Way::Right { start + from } else { start - to + 1 };
        [placed("fill", (left(0, filled), top, filled, 1)), placed("edge-ink", (left(filled, end), top, end - filled, 1))]
    })
}

fn ear(width: i32, inside: Vec<Element>) -> Element {
    let back = sized(shape("ear", "plate-back skin-3", "4", "0xff0d0d0d", "1"), (width, EAR_HEIGHT + EAR_OVERLAP));
    let shine = line("shine").with("style", format!("width: {}px", width - 2 * SHINE_INSET));
    let joined = [
        placed("fill", (1, EAR_HEIGHT, width - 1, EAR_OVERLAP)),
        placed("fill", (width, EAR_HEIGHT, CURVE - 1, 2)),
        placed("edge-ink", (0, EAR_HEIGHT, 1, EAR_OVERLAP)),
    ];
    let row = line("strip").with("style", format!("padding: 0px {EAR_PADDING}px; height: {}px", EAR_HEIGHT + 2)).holding(inside);
    placed("over", (0, 0, width + CURVE, EAR_HEIGHT + EAR_OVERLAP))
        .with("id", EAR)
        .holding([back, shine])
        .holding(joined)
        .holding(curve(Way::Right, width - 1, EAR_HEIGHT))
        .holding([row])
}

fn joined_popup((width, height): (i32, i32), left: i32, inside: Element) -> Element {
    let place = format!("left: {left}px; width: {width}px; height: {}px", height + EAR_OVERLAP);
    let back = shape("popup", "plate-back skin-3", "4", "0xff0d0d0d", "1").with("style", place);
    let shine = line("shine").with("style", format!("left: {}px; width: {}px", left + SHINE_INSET, width - 2 * SHINE_INSET));
    let joined = [placed("fill", (left, height, width, EAR_OVERLAP)), placed("fill", (1, height, left + width + CURVE - 2, 2))];
    let side: Vec<Element> = match left {
        0 => vec![placed("edge-ink", (0, height, 1, EAR_OVERLAP))],
        _ => curve(Way::Left, left, height).collect(),
    };
    sized(line("tight"), (left + width + CURVE, height + EAR_OVERLAP))
        .holding([back, shine])
        .holding(joined)
        .holding(side)
        .holding(curve(Way::Right, left + width - 1, height))
        .holding([placed("over", (left, 0, width, height)).holding([inside])])
}

fn grip(height: i32) -> Element {
    let top = (height - DOTS_HEIGHT) / 2;
    let dots = (0..5).flat_map(|down| (0..2).map(move |across| at(line("grip-dot"), 1 + across * 4, top + down * 4)));
    sized(element("ui-region", "grip").with("id", GRIP), (GRIP_WIDTH, height)).holding(dots)
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Joint {
    Flush,
    Joined,
    Loose,
}

#[derive(Clone, Copy)]
enum Turn {
    Fold,
    Unfold,
}

fn fold(turn: Turn, height: i32) -> Element {
    let far = MARK - 1;
    let lines: &[(i32, i32, i32, i32)] = match turn {
        Turn::Fold => &[(0, far - 1, MARK, 2)],
        Turn::Unfold => &[(0, 0, MARK, 2), (0, far, MARK, 1), (0, 0, 1, MARK), (far, 0, 1, MARK)],
    };
    let mark = lines.iter().map(|&place| placed("mark-ink", place).with("tags", "#icon"));
    let ground = sized(line("fold-ground").with("tags", GROUND), (FOLD_WIDTH, height));
    let region = element("ui-region", "fold dynamic-brightness-and-shadow-under").with("id", FOLD);
    sized(region, (FOLD_WIDTH, height)).holding([ground, line("mark").holding(mark)])
}

pub fn title_of(widgets: &[Widget]) -> Option<&str> {
    widgets.iter().find_map(|widget| if let Kind::Title(title) = &widget.kind { Some(title.as_str()) } else { None })
}

impl Measures<'_> {
    fn cells(&mut self, widgets: &[&Widget]) -> (Vec<Element>, i32) {
        let mut width = 0;
        let mut cells = Vec::with_capacity(widgets.len());
        for widget in widgets {
            if matches!(widget.kind, Kind::Separator) {
                width += DIVIDER + GAP;
                cells.push(sized(line("tight"), (DIVIDER, SLOT)).holding([line("divider")]));
                continue;
            }
            let room = self.snug(widget);
            width += room + GAP;
            cells.push(wide(line("tight"), room).holding([self.widget(widget, room)]));
        }
        (cells, width)
    }

    pub fn quick_bar(&mut self, widgets: &[Widget], tip: &str) -> Vec<Element> {
        let (ears, shown): (Vec<&Widget>, Vec<&Widget>) = widgets
            .iter()
            .filter(|widget| !matches!(widget.kind, Kind::Title(_)))
            .partition(|widget| matches!(widget.kind, Kind::Group { .. }));
        let mut cells = vec![grip(SLOT), fold(Turn::Fold, SLOT).with("title", tip)];
        let (own, room) = self.cells(&shown);
        cells.extend(own);
        let size = (GRIP_WIDTH + GAP + FOLD_WIDTH + 2 * PADDING + room, SLOT + 2 * PADDING);
        let row = line("strip").with("style", format!("padding: {PADDING}px")).holding(cells);
        let inside: Vec<&Widget> = ears.iter().flat_map(|ear| ear.kind.inside()).collect();
        if inside.is_empty() {
            return self.dressed(sized(line("tight"), size).holding([bar(size, 0, row)]));
        }
        self.is_bare = true;
        let (inside, room) = self.cells(&inside);
        self.is_bare = false;
        let width = room - GAP + 2 * EAR_PADDING;
        let whole = (size.0.max(width + CURVE), size.1 + EAR_HEIGHT);
        self.dressed(sized(line("tight"), whole).holding([bar(size, EAR_HEIGHT, row), ear(width, inside)]))
    }

    pub fn folded_bar(&mut self, title: &str) -> Vec<Element> {
        let owner = element("canvas", "badge").with("id", OWNER).with("params", "");
        let row = line("strip").with("style", format!("padding: {FOLDED_PADDING}px {PADDING}px"));
        let row = row.holding([grip(ICON), owner, fold(Turn::Unfold, ICON).with("title", title)]);
        self.dressed(sized(line("tight"), FOLDED).holding([bar(FOLDED, 0, row)]))
    }

    pub fn title_above(&mut self, title: &str) -> Vec<Element> {
        let width = self.width_of(title, "9", false) + TITLE_PADDING;
        let words = element("span", "words").saying(title).with("params", "");
        let row = line("strip").with("style", format!("padding: 5px {}px", TITLE_PADDING / 2)).holding([words]);
        self.dressed(plate((width, TITLE_HEIGHT), row))
    }

    pub fn popup(&mut self, widgets: &[Widget], shape: Option<((i32, i32), Joint)>) -> Vec<Element> {
        let room = self.snug_of(widgets);
        let inside = wide(element("div", "stack").with("id", BODY), room).holding(self.all(widgets, room));
        let inside = line("tight").with("style", format!("padding: {POPUP_PADDING}px")).holding([inside]);
        match shape {
            None => self.dressed(inside),
            Some((size, Joint::Loose)) => self.dressed(plate(size, inside)),
            Some((size, Joint::Flush)) => self.dressed(joined_popup(size, 0, inside)),
            Some((size, Joint::Joined)) => self.dressed(joined_popup(size, CURVE, inside)),
        }
    }

    fn dressed(&self, plate: Element) -> Vec<Element> {
        let mut root = plate.with("id", FRAME).with("theme", "classic");
        darken(&mut root);
        vec![root, style(STYLE), style(CARD_STYLE), style(STRIP_STYLE)]
    }
}
