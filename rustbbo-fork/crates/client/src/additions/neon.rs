//! What the people who play with the HabboStuff launcher are doing. The launcher tells it; nothing of it goes to the hotel.

use ahash::AHashMap;
use proto::messages::UnitKind;

use super::pictures::adopt;
use crate::engine::assets::AssetStore;
use crate::modules::game_avatar::Units;

/// Beside the name of who plays with the launcher.
pub const LAUNCHER_MARK: &str = "neon_mark";
const MARK: [(&str, &[u8]); 1] = [(LAUNCHER_MARK, include_bytes!("../../branding/neon/mark.png"))];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Doing {
    Playing,
    Music,
    Call,
    Talking,
    Muted,
    MusicInCall,
    MusicTalking,
    MusicMuted,
}

impl Doing {
    /// In the words of the launcher. A word this game does not know yet still means that they play with it.
    pub fn of(word: &str) -> Self {
        match word {
            "musica" => Self::Music,
            "chamada" => Self::Call,
            "falando" => Self::Talking,
            "mudo" => Self::Muted,
            "musica-chamada" => Self::MusicInCall,
            "musica-falando" => Self::MusicTalking,
            "musica-mudo" => Self::MusicMuted,
            _ => Self::Playing,
        }
    }

    fn picture(self) -> Option<(&'static str, &'static [u8])> {
        Some(match self {
            Self::Playing => return None,
            Self::Music => ("neon_music", include_bytes!("../../branding/neon/music.png")),
            Self::Call => ("neon_call", include_bytes!("../../branding/neon/call.png")),
            Self::Talking => ("neon_talking", include_bytes!("../../branding/neon/talking.png")),
            Self::Muted => ("neon_muted", include_bytes!("../../branding/neon/muted.png")),
            Self::MusicInCall => ("neon_music_call", include_bytes!("../../branding/neon/music_call.png")),
            Self::MusicTalking => ("neon_music_talking", include_bytes!("../../branding/neon/music_talking.png")),
            Self::MusicMuted => ("neon_music_muted", include_bytes!("../../branding/neon/music_muted.png")),
        })
    }

    /// The strip that turns over the head. Who only plays has none: the mark beside the name tells it.
    pub fn strip(self) -> Option<&'static str> {
        self.picture().map(|(name, _)| name)
    }
}

#[derive(Debug, Default)]
pub struct Neons {
    people: AHashMap<String, Doing>,
    kept: Vec<&'static str>,
}

impl Neons {
    /// Everybody at once. A picture is only read when the first person needs it.
    pub fn show(&mut self, assets: &mut AssetStore, people: Vec<(String, Doing)>) {
        if !people.is_empty() && self.kept.is_empty() {
            adopt(assets, &MARK);
            self.kept.push(LAUNCHER_MARK);
        }
        for picture in people.iter().filter_map(|(_, doing)| doing.picture()) {
            if !self.kept.contains(&picture.0) {
                adopt(assets, &[picture]);
                self.kept.push(picture.0);
            }
        }
        self.people = people.into_iter().collect();
    }

    pub fn put_out(&mut self) {
        self.people.clear();
    }

    pub fn light(&self, units: &mut Units) {
        for unit in units.map.values_mut().filter(|unit| unit.info.kind == UnitKind::User) {
            unit.neon.doing = self.people.get(&unit.info.name).copied();
        }
    }
}

#[cfg(test)]
mod tests {
    use assets::image::decode_png;

    use super::*;
    use crate::modules::game_avatar::{NEON_FRAMES, NEON_SIZE};

    #[test]
    fn every_word_of_the_launcher_has_its_own_strip() {
        let words = ["musica", "chamada", "falando", "mudo", "musica-chamada", "musica-falando", "musica-mudo"];
        let pictures = words.map(|word| Doing::of(word).picture().expect("a strip"));
        for (name, png) in pictures {
            let image = decode_png(png).expect("a picture");
            assert_eq!((image.width, image.height), (u32::from(NEON_SIZE.0) * NEON_FRAMES, u32::from(NEON_SIZE.1)), "{name}");
            assert_eq!(pictures.iter().filter(|other| other.0 == name).count(), 1, "{name}");
        }
        assert_eq!((Doing::of("launcher").strip(), Doing::of("dancando")), (None, Doing::Playing));
    }
}
