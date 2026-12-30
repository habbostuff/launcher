use serde::{Deserialize, Serialize};

use crate::api::FloorPlan;
use crate::windows::Page;

/// A window of the client is about to open.
#[plugin_macros::cancellable]
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Opening {
    /// Which one.
    pub page: Page,
}

/// A window of the client that is now open.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Opened {
    /// Which one.
    pub page: Page,
}

/// A window of the client that is now closed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Closed {
    /// Which one.
    pub page: Page,
}

choices! {
    /// Why what is drawn in the editor of the floor changed.
    FloorChange {
        /// It came from the room: the editor opened, or went back to the floor of the room.
        Loaded,
        /// The player drew something, and has let go of the button of the mouse.
        Drawn,
        /// A plugin changed it with `FloorEditor.set_plan(…)`.
        ByPlugin,
    }
}

/// What is drawn in the editor of the floor changed.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct FloorPlanChange {
    /// What is drawn now.
    pub plan: FloorPlan,
    /// Why it changed.
    pub why: FloorChange,
}

/// What the user answered to a question of the plugin.
#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
pub struct Answered {
    /// What they were asked.
    pub question: String,
    /// Whether they said yes.
    pub is_yes: bool,
    /// What they wrote, when they were asked for a text.
    pub text: String,
}

impl Answered {
    /// Whether they said yes to this question: `if answer.is_yes_to("Forget the notes?") { … }`.
    pub fn is_yes_to(&self, question: &str) -> bool {
        self.is_yes && self.question == question
    }
}
