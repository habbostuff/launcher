use std::panic::Location;

use super::shown::{Shown, Thing, Use};
use super::{Client, Pending, Purpose, verdict};
use crate::actions::Argument;
use crate::color::Color;
use crate::program::Program;
use crate::belongings::Carried;
use crate::ui::{Change, SlotLook, SlotTouch, Touch, number_text};

/// A window of the plugin that is open. Its things are named by what the user reads beside them, a field without a label by its
/// placeholder, a row that is clicked whole by its first text, and those of a view written in HTML by their `id`. When there are
/// several with the same name, `row` says which one.
pub struct Window<'c, P: Program> {
    client: &'c mut Client<P>,
    action: usize,
    /// What is read in the row it only looks at.
    rows: Vec<String>,
}

impl<'c, P: Program> Window<'c, P> {
    pub(super) fn new(client: &'c mut Client<P>, action: usize) -> Self {
        Self { client, action, rows: Vec::new() }
    }

    fn given(&self) -> Argument {
        self.client.open.get(&self.action).cloned().unwrap_or(Argument::Nothing)
    }

    #[track_caller]
    fn look(&mut self) -> Shown {
        let given = self.given();
        let mut shown = Shown::of(&self.client.view(self.action, given, None));
        for row in &self.rows {
            shown.keep_row(row);
        }
        shown
    }

    /// Everything there is in the window, although only a row is looked at.
    #[track_caller]
    fn whole_story(&mut self) -> String {
        let given = self.given();
        Shown::of(&self.client.view(self.action, given, None)).story()
    }

    /// Only the row where this is read, to use what is in it: `window.row("Pip").click("Remove")`.
    ///
    /// A row is what a `ui.row`, a `ui.column`, a `ui.group` or a line of a `ui.grid` has inside.
    #[track_caller]
    pub fn row(&mut self, text: &str) -> Window<'_, P> {
        let rows = self.rows.iter().cloned().chain([text.to_owned()]).collect();
        let mut row = Window { client: &mut *self.client, action: self.action, rows };
        if row.look().is_empty() {
            panic!("there is no row with \"{text}\". {}", row.whole_story());
        }
        row
    }

    #[track_caller]
    fn touch(&mut self, id: u32, change: Change) {
        let given = self.given();
        self.client.view(self.action, given, Some(Touch { id, change }));
    }

    #[track_caller]
    fn find(&mut self, what: &str, label: &str, fits: impl Fn(&Use) -> bool) -> Thing {
        match self.look().only(what, label, fits) {
            Ok(thing) => thing,
            Err(why) => {
                let place = self.rows.last().map(|row| format!("in the row \"{row}\" ")).unwrap_or_default();
                panic!("{place}{why}. {}", self.whole_story());
            }
        }
    }

    #[track_caller]
    fn usable(&mut self, what: &str, label: &str, fits: impl Fn(&Use) -> bool) -> Thing {
        let thing = self.find(what, label, fits);
        assert!(thing.is_enabled, "the {what} \"{label}\" is grey now: it cannot be used");
        thing
    }

    /// Turns a switch on or off.
    #[track_caller]
    pub fn toggle(&mut self, label: &str) -> &mut Self {
        let thing = self.usable("switch", label, |does| matches!(does, Use::Toggle { .. }));
        self.touch(thing.id, Change::Clicked);
        self
    }

    /// Clicks on a button, a link or a picture. If it asks first, `client.say_yes()` goes on.
    #[track_caller]
    pub fn click(&mut self, label: &str) -> &mut Self {
        let thing = self.usable("button", label, |does| matches!(does, Use::Click { .. }));
        let touch = Touch { id: thing.id, change: Change::Clicked };
        match thing.does {
            Use::Click { question } if !question.is_empty() => {
                let purpose = Purpose::Touch { action: self.action, given: self.given(), touch };
                self.client.pending.push(Pending { question, first: String::new(), purpose });
            }
            _ => self.touch(touch.id, touch.change),
        }
        self
    }

    /// Writes a text in a field, instead of the one it has.
    #[track_caller]
    pub fn write(&mut self, label: &str, text: &str) -> &mut Self {
        let thing = self.usable("field", label, |does| matches!(does, Use::Write { .. }));
        self.touch(thing.id, Change::Text(text.to_owned()));
        self
    }

    #[track_caller]
    fn touch_slot(&mut self, number: u32, change: Change) -> &mut Self {
        let thing = self.usable("slot", &number.to_string(), |does| matches!(does, Use::Slot { .. }));
        self.touch(thing.id, change);
        self
    }

    /// Clicks a slot, by its number.
    #[track_caller]
    pub fn click_slot(&mut self, number: u32) -> &mut Self {
        self.touch_slot(number, Change::Slot(SlotTouch::Clicked))
    }

    /// Clicks a slot with the right button, by its number.
    #[track_caller]
    pub fn right_click_slot(&mut self, number: u32) -> &mut Self {
        self.touch_slot(number, Change::Slot(SlotTouch::ClickedRight))
    }

    /// Leaves something on a slot, as if it went with the pointer.
    #[track_caller]
    pub fn drop_on_slot(&mut self, number: u32, what: Carried) -> &mut Self {
        self.touch_slot(number, Change::Slot(SlotTouch::Dropped(what)))
    }

    /// Drags a slot to another one, by their numbers.
    #[track_caller]
    pub fn move_slot(&mut self, from: u32, to: u32) -> &mut Self {
        self.touch_slot(to, Change::Slot(SlotTouch::Moved(from)))
    }

    /// Drags a slot out of the view, by its number.
    #[track_caller]
    pub fn pull_slot(&mut self, number: u32) -> &mut Self {
        self.touch_slot(number, Change::Slot(SlotTouch::PulledOut))
    }

    /// What a slot shows, by its number.
    #[track_caller]
    pub fn slot(&mut self, number: u32) -> SlotLook {
        match self.find("slot", &number.to_string(), |does| matches!(does, Use::Slot { .. })).does {
            Use::Slot { look } => look,
            _ => SlotLook::default(),
        }
    }

    /// Moves a slider to a number.
    #[track_caller]
    pub fn slide(&mut self, label: &str, to: impl Into<f64>) -> &mut Self {
        let (thing, to) = (self.usable("slider", label, |does| matches!(does, Use::Slide { .. })), to.into());
        if let Use::Slide { least, most, .. } = thing.does {
            assert!((least..=most).contains(&to), "the slider \"{label}\" goes from {least} to {most}: it cannot be moved to {to}");
        }
        self.touch(thing.id, Change::Number(to));
        self
    }

    /// Writes a number in its field, and leaves it. One without a name is called by its tip.
    #[track_caller]
    pub fn number(&mut self, label: &str, to: impl Into<f64>) -> &mut Self {
        let (thing, to) = (self.usable("number", label, |does| matches!(does, Use::Count { .. })), to.into());
        if let Use::Count { least, most, .. } = thing.does {
            self.touch(thing.id, Change::Number(to.max(least).min(most)));
        }
        self
    }

    /// Picks one of the choices of a menu, by what the user reads.
    #[track_caller]
    pub fn pick(&mut self, label: &str, option: &str) -> &mut Self {
        let thing = self.usable("menu", label, |does| matches!(does, Use::Pick { .. }));
        let Use::Pick { options, .. } = &thing.does else { return self };
        let index = options.iter().position(|known| known == option);
        let Some(index) = index else { panic!("\"{label}\" has no \"{option}\". It has: {}", options.join(", ")) };
        self.touch(thing.id, Change::Picked(index as u32));
        self
    }

    /// Picks a color.
    #[track_caller]
    pub fn paint(&mut self, label: &str, color: Color) -> &mut Self {
        let thing = self.usable("color", label, |does| matches!(does, Use::Paint { .. }));
        self.touch(thing.id, Change::Color(color));
        self
    }

    /// Opens a tab.
    #[track_caller]
    pub fn tab(&mut self, title: &str) -> &mut Self {
        let shown = self.look();
        let found = shown.tabs.iter().find_map(|(id, titles)| Some((*id, titles.iter().position(|known| known == title)?)));
        let Some((id, index)) = found else { panic!("there is no tab \"{title}\". {}", shown.story()) };
        self.touch(id, Change::Picked(index as u32));
        self
    }

    /// Whether this text is written somewhere in the window.
    #[track_caller]
    #[must_use = "put it inside `assert!(…)`"]
    pub fn shows(&mut self, text: &str) -> bool {
        let shown = self.look();
        let is_shown = shown.says(text);
        let is = if is_shown { "is" } else { "is not" };
        verdict::keep(Location::caller(), format!("\"{text}\" {is} in the window. {}", shown.story()));
        is_shown
    }

    /// Whether a switch is on.
    #[track_caller]
    pub fn is_on(&mut self, label: &str) -> bool {
        matches!(self.find("switch", label, |does| matches!(does, Use::Toggle { .. })).does, Use::Toggle { is_on: true })
    }

    /// Whether something can be used now, or is grey.
    #[track_caller]
    pub fn is_enabled(&mut self, label: &str) -> bool {
        self.find("thing", label, |_| true).is_enabled
    }

    /// What a field, a slider or a menu has now, as the user reads it.
    #[track_caller]
    pub fn value(&mut self, label: &str) -> String {
        let valued = |does: &Use| !matches!(does, Use::Click { .. });
        match self.find("thing with a value", label, valued).does {
            Use::Click { .. } => String::new(),
            Use::Toggle { is_on } => if is_on { "on" } else { "off" }.to_owned(),
            Use::Write { value } => value,
            Use::Slide { value, .. } => value.to_string(),
            Use::Count { value, decimals, .. } => number_text(value, decimals),
            Use::Pick { options, chosen } => chosen.and_then(|chosen| options.get(chosen as usize).cloned()).unwrap_or_default(),
            Use::Slot { look } => look.label,
            Use::Paint { value } => format!("#{:06X}", value.number()),
        }
    }

    /// Everything that is in the window, with what is in the same row together.
    #[track_caller]
    pub fn story(&mut self) -> String {
        self.look().story()
    }
}
