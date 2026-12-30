use serde::Deserialize;

use crate::additions::{CALL, CALL_LOCKED_ICON, RADIO, RADIO_LOCKED_ICON, ToolbarAddition};
use crate::host::{Ctx, Event, Frame};
use crate::windows::view_panel::{Layer, Panel};

const VIEW: &str = "locked";
const TITLE: &str = "locked_title";
const BACK: &str = "locked_back";
const LEFT: i32 = 4;
pub const HEIGHT: i32 = 33;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Part {
    Call,
    Music,
}

impl Part {
    fn title(self) -> &'static str {
        match self {
            Self::Call => "Sem a chamada",
            Self::Music => "Sem a música",
        }
    }

    pub fn button(self) -> ToolbarAddition {
        let (id, image) = match self {
            Self::Call => (CALL, CALL_LOCKED_ICON),
            Self::Music => (RADIO, RADIO_LOCKED_ICON),
        };
        ToolbarAddition { id, image: image.into(), tip: self.title().into(), count: 0, is_active: false }
    }
}

/// What the team took from this player, with when it comes back.
#[derive(Debug, Clone, Default, PartialEq, Eq, Deserialize)]
pub struct Locked {
    #[serde(rename = "chamada")]
    pub call: Option<String>,
    #[serde(rename = "musica")]
    pub music: Option<String>,
}

impl Locked {
    pub fn back(&self, part: Part) -> Option<&str> {
        match part {
            Part::Call => self.call.as_deref(),
            Part::Music => self.music.as_deref(),
        }
    }
}

/// The locked buttons of the bar and the block that says until when.
#[derive(Default)]
pub struct Locks {
    locked: Locked,
    shown: Option<Part>,
    panel: Option<Panel>,
}

impl Locks {
    /// The same locks again leave the block as it is. Tells whether they changed.
    pub fn hear(&mut self, locked: Locked) -> bool {
        if self.locked == locked {
            return false;
        }
        *self = Self { locked, ..Self::default() };
        true
    }

    pub fn has(&self, part: Part) -> bool {
        self.locked.back(part).is_some()
    }

    pub fn is_shown(&self, part: Part) -> bool {
        self.shown == Some(part)
    }

    /// A press of the button of this part, which only shows or hides the block. Tells whether it is locked.
    pub fn press(&mut self, part: Part) -> bool {
        if self.has(part) {
            self.shown = (self.shown != Some(part)).then_some(part);
            self.panel = None;
        }
        self.has(part)
    }

    pub fn event(&mut self, ctx: &Ctx, event: &Event) {
        if let Some(panel) = &mut self.panel {
            panel.clicked(&ctx.state.ui, event);
        }
    }

    pub fn draw(&mut self, ctx: &mut Ctx, frame: &mut Frame, top: i32) {
        let Some((part, back)) = self.shown.and_then(|part| Some((part, self.locked.back(part)?))) else { return };
        if self.panel.is_none() {
            self.panel = Panel::open(ctx, VIEW, Layer::Window).map(|panel| {
                let mut panel = panel.measured().anchored();
                panel.window.caption(TITLE, part.title());
                panel.window.caption(BACK, back);
                panel
            });
        }
        if let Some(panel) = &mut self.panel {
            panel.window.origin = (LEFT, top);
            panel.draw(ctx, frame, &[]);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn without_call() -> Locks {
        let mut locks = Locks::default();
        locks.hear(Locked { call: Some("Volta 29/12, 22:05".into()), music: None });
        locks
    }

    #[test]
    fn only_the_button_of_a_locked_part_shows_the_block() {
        let mut locks = without_call();
        assert!(!locks.press(Part::Music) && !locks.is_shown(Part::Music));
        assert!(locks.press(Part::Call) && locks.is_shown(Part::Call));
        assert!(locks.press(Part::Call) && !locks.is_shown(Part::Call), "the second press hides it");
    }

    #[test]
    fn the_same_locks_again_do_not_close_the_block() {
        let mut locks = without_call();
        locks.press(Part::Call);
        assert!(!locks.hear(locks.locked.clone()) && locks.is_shown(Part::Call));
        assert!(locks.hear(Locked::default()) && !locks.is_shown(Part::Call) && !locks.has(Part::Call));
    }
}
