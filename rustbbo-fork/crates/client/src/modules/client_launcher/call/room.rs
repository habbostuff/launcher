use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq, Deserialize)]
pub enum Step {
    #[default]
    #[serde(rename = "fora")]
    Out,
    #[serde(rename = "entrando")]
    Entering,
    #[serde(rename = "dentro")]
    Inside,
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
pub struct Person {
    pub nick: String,
    #[serde(rename = "visual")]
    pub figure: Option<String>,
}

#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
pub struct Talker {
    #[serde(flatten)]
    pub person: Person,
    #[serde(rename = "mudo")]
    pub is_muted: bool,
    #[serde(rename = "calado")]
    pub is_silenced: bool,
}

/// The call as the launcher tells it. Whoever is inside comes first among its people.
#[derive(Debug, Clone, Default, PartialEq, Deserialize)]
pub struct Room {
    #[serde(rename = "passo")]
    pub step: Step,
    #[serde(rename = "mudo")]
    pub is_muted: bool,
    #[serde(rename = "som")]
    pub has_sound: bool,
    pub volume: u8,
    #[serde(rename = "pessoas")]
    pub people: Vec<Talker>,
    #[serde(rename = "chamando")]
    pub calling: Vec<Person>,
    #[serde(rename = "livres")]
    pub free: Vec<Person>,
}

impl Room {
    pub fn is_inside(&self) -> bool {
        self.step == Step::Inside
    }

    pub fn me(&self) -> Option<&str> {
        self.people.first().filter(|_| self.is_inside()).map(|me| me.person.nick.as_str())
    }

    pub fn others(&self) -> &[Talker] {
        let own = usize::from(self.is_inside()).min(self.people.len());
        &self.people[own..]
    }
}

/// What the player asks the launcher for.
#[derive(Debug, Clone, PartialEq, Serialize)]
#[serde(tag = "faz", rename_all = "snake_case")]
pub enum Order {
    Entrar,
    Sair,
    Microfone { ligado: bool },
    Som { ligado: bool },
    Volume { volume: u8 },
    Calar { nick: String, sim: bool },
    Chamar { nick: String },
}
