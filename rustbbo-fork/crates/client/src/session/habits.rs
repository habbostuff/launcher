//! HabboStuff: what the player turns on and off by writing `:afk` and `:typing`.

use std::path::Path;

use platform::storage;

const FILE: &str = "hides_typing";
const YES: &str = "true";

#[derive(Debug, Default)]
pub struct Habits {
    /// Never saved: it goes with the player from room to room and ends with the game.
    stays_awake: bool,
    hides_typing: bool,
}

impl Habits {
    pub fn load(dir: Option<&Path>) -> Self {
        Self { hides_typing: storage::read(dir, FILE).is_some_and(|text| text.trim() == YES), ..Self::default() }
    }

    pub fn stays_awake(&self) -> bool {
        self.stays_awake
    }

    pub fn hides_typing(&self) -> bool {
        self.hides_typing
    }

    pub fn switch_awake(&mut self) -> bool {
        self.stays_awake = !self.stays_awake;
        self.stays_awake
    }

    pub fn switch_typing(&mut self, dir: Option<&Path>) -> bool {
        self.hides_typing = !self.hides_typing;
        storage::save(dir, FILE, self.hides_typing.to_string());
        self.hides_typing
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn only_the_typing_is_remembered_after_the_game_closes() {
        let dir = std::env::temp_dir().join(format!("habbostuff-habits-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("a folder");
        let mut habits = Habits::load(Some(&dir));
        assert_eq!((habits.stays_awake(), habits.hides_typing()), (false, false));
        assert!(habits.switch_awake() && habits.switch_typing(Some(&dir)));
        habits = Habits::load(Some(&dir));
        assert_eq!((habits.stays_awake(), habits.hides_typing()), (false, true));
        assert!(!habits.switch_typing(Some(&dir)));
        assert!(!Habits::load(Some(&dir)).hides_typing());
        std::fs::remove_dir_all(&dir).expect("removed");
    }
}
