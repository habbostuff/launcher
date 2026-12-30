use assets::image::Rgba;

use crate::engine::assets::{AssetStore, Decoded};

pub const PORTRAIT: &str = "launcher_portrait";

#[derive(Debug, Default)]
pub struct AddedPortrait {
    nick: Option<String>,
    is_turned: bool,
}

impl AddedPortrait {
    pub fn hang(&mut self, assets: &mut AssetStore, nick: String, image: Rgba) {
        self.take_down(assets);
        assets.keep(PORTRAIT, Decoded::Image(image));
        self.nick = Some(nick);
    }

    pub fn take_down(&mut self, assets: &mut AssetStore) {
        if self.nick.take().is_some() {
            assets.release(PORTRAIT);
        }
    }

    pub fn is_of(&self, nick: &str) -> bool {
        self.nick.as_deref() == Some(nick)
    }

    pub fn is_turned(&self) -> bool {
        self.is_turned
    }

    pub fn turn(&mut self) {
        self.is_turned = !self.is_turned;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_turned_portrait_stays_turned_for_the_next_person() {
        let mut portrait = AddedPortrait { nick: Some("Lua".into()), ..Default::default() };
        portrait.turn();
        portrait.nick = Some("Sol".into());
        assert_eq!((portrait.is_of("Lua"), portrait.is_of("Sol"), portrait.is_turned()), (false, true, true));
    }
}
