use markup::html::Element;
use plugins::ui::SlotLook;

use super::elements::{element, named, wide};
use super::letters::Ground;
use super::measures::Measures;
use super::names::Name;
use crate::windows::text_width;

pub const SLOT: i32 = 40;
pub const SLOT_GAP: i32 = 4;
const MARK_INSET: i32 = 3;

fn line(class: &str) -> Element {
    element("div", class)
}

fn plus() -> [Element; 2] {
    [line("plus-across"), line("plus-down")]
}

impl Measures<'_> {
    fn digits_width(&mut self, digits: &str) -> i32 {
        text_width(self.ui, self.text, &Ground::Card.words(digits, "9", false))
    }

    fn mark(&self, id: u32, file: &str) -> Element {
        let (width, height) = (self.picture)(file).unwrap_or_default();
        let (left, top) = (SLOT - MARK_INSET - width, SLOT - MARK_INSET - height);
        let place = format!("position: absolute; left: {left}px; top: {top}px; width: {width}px; height: {height}px");
        named(element("canvas", ""), Name::TabIcon(id, 0)).with("style", place).with("params", "")
    }

    pub(super) fn slot(&mut self, id: u32, look: &SlotLook) -> Element {
        match self.ground {
            Ground::Window => self.light_slot(id, look),
            Ground::Card => self.dark_slot(id, look),
        }
    }

    fn light_slot(&mut self, id: u32, look: &SlotLook) -> Element {
        let mut inside = Vec::new();
        if look.picture.is_some() {
            inside.push(named(element("canvas", "slot-picture"), Name::Picture(id)).with("params", ""));
        } else {
            inside.extend(plus());
        }
        if !look.label.is_empty() {
            inside.push(element("span", "slot-number cell-number").saying(&*look.label).with("params", ""));
        }
        if let Some(count) = look.count.filter(|_| look.picture.is_some()) {
            let digits = count.to_string();
            let width = self.digits_width(&digits) + 4;
            let class = if count == 0 { "slot-digits cell-gone" } else { "slot-digits cell-digits" };
            let words = wide(element("span", class), width + 2).saying(digits).with("params", "");
            let place = format!("left: {}px; width: {width}px", SLOT - 2 - width);
            inside.push(line("cell-count").with("style", place).holding([words]));
        }
        inside.extend(look.mark.as_ref().map(|mark| self.mark(id, mark.file())));
        let cell = element("ui-border", "cell skin-5").with("params", "").holding(inside);
        named(element("ui-region", "slot"), Name::Widget(id)).holding([cell])
    }

    fn dark_slot(&mut self, id: u32, look: &SlotLook) -> Element {
        let is_gone = look.count == Some(0);
        let (edge, ground) = if look.is_active { (" active-edge", " active-ground") } else { ("", "") };
        let mut inside =
            vec![line(&format!("slot-across{edge}")), line(&format!("slot-down{edge}")), line(&format!("slot-ground{ground}"))];
        if look.picture.is_some() {
            inside.push(named(element("canvas", "slot-picture"), Name::Picture(id)).with("params", ""));
        } else {
            inside.extend(plus());
        }
        if !look.label.is_empty() {
            inside.push(element("span", "slot-number").saying(&*look.label).with("params", ""));
        }
        if let Some(mark) = &look.mark {
            inside.push(self.mark(id, mark.file()));
        } else if let Some(count) = look.count.filter(|_| look.picture.is_some()) {
            let count = count.to_string();
            let width = self.digits_width(&count) + 4;
            let digits = wide(element("span", if is_gone { "slot-digits none-left" } else { "slot-digits" }), width + 2).saying(count);
            let back = line("slot-count").with("style", format!("left: {}px; width: {width}px", SLOT - 2 - width));
            inside.push(back.holding([digits.with("params", "")]));
        }
        named(element("ui-region", "slot"), Name::Widget(id)).holding(inside)
    }
}
