//! HabboStuff: who is not seen on this screen, by the choice of the player or of the team of the launcher. Nothing is sent to the hotel.

use std::path::Path;

use platform::storage;

const FILE: &str = "hidden_people";
const MOST: usize = 500;

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct HiddenPerson {
    pub id: i32,
    pub name: String,
}

/// The last one hidden comes first.
#[derive(Debug, Default)]
pub struct HiddenPeople {
    people: Vec<HiddenPerson>,
    /// Those the team took out, in lower case. The launcher tells them each time: they are never saved.
    taken_out: Vec<String>,
    revision: u32,
}

fn decode(text: &str) -> Vec<HiddenPerson> {
    let person = |line: &str| {
        let (id, name) = line.split_once('\t')?;
        Some(HiddenPerson { id: id.parse().ok()?, name: name.to_owned() })
    };
    text.lines().filter_map(person).take(MOST).collect()
}

fn encode(people: &[HiddenPerson]) -> String {
    people.iter().map(|person| format!("{}\t{}\n", person.id, person.name)).collect()
}

impl HiddenPeople {
    pub fn load(dir: Option<&Path>) -> Self {
        Self { people: storage::read(dir, FILE).map(|text| decode(&text)).unwrap_or_default(), ..Self::default() }
    }

    fn save(&mut self, dir: Option<&Path>) {
        self.revision += 1;
        storage::save(dir, FILE, encode(&self.people));
    }

    pub fn hide(&mut self, id: i32, name: &str, dir: Option<&Path>) {
        self.people.retain(|person| person.id != id);
        self.people.insert(0, HiddenPerson { id, name: name.replace(['\t', '\n', '\r'], " ") });
        self.people.truncate(MOST);
        self.save(dir);
    }

    pub fn show(&mut self, id: i32, dir: Option<&Path>) {
        self.people.retain(|person| person.id != id);
        self.save(dir);
    }

    pub fn hides(&self, id: i32) -> bool {
        self.people.iter().any(|person| person.id == id)
    }

    /// Tells whether anybody changed.
    pub fn take_out(&mut self, names: &[String]) -> bool {
        let names: Vec<_> = names.iter().map(|name| name.to_lowercase()).collect();
        let has_changed = names != self.taken_out;
        self.taken_out = names;
        has_changed
    }

    pub fn is_taken_out(&self, name: &str) -> bool {
        !self.taken_out.is_empty() && self.taken_out.contains(&name.to_lowercase())
    }

    pub fn people(&self) -> &[HiddenPerson] {
        &self.people
    }

    pub fn revision(&self) -> u32 {
        self.revision
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn who_is_hidden_stays_hidden_after_the_game_closes() {
        let dir = std::env::temp_dir().join(format!("habbostuff-hidden-{}", std::process::id()));
        std::fs::create_dir_all(&dir).expect("a folder");
        let mut hidden = HiddenPeople::load(Some(&dir));
        assert!(hidden.people().is_empty());
        for (id, name) in [(7, "Pip"), (8, ",=Sol\t:"), (7, "Pip")] {
            hidden.hide(id, name, Some(&dir));
        }
        hidden = HiddenPeople::load(Some(&dir));
        assert_eq!(hidden.people().iter().map(|person| person.name.as_str()).collect::<Vec<_>>(), ["Pip", ",=Sol :"]);
        hidden.show(7, Some(&dir));
        hidden = HiddenPeople::load(Some(&dir));
        assert_eq!((hidden.hides(7), hidden.hides(8)), (false, true));
        std::fs::remove_dir_all(&dir).expect("removed");
    }

    #[test]
    fn who_the_team_took_out_is_known_by_name_and_never_saved() {
        let mut hidden = HiddenPeople::default();
        assert!(hidden.take_out(&["Lua".into(), "ÉLIO".into()]) && !hidden.take_out(&["lua".into(), "Élio".into()]));
        assert_eq!((hidden.is_taken_out("LUA"), hidden.is_taken_out("élio"), hidden.is_taken_out("Sol")), (true, true, false));
        assert!(hidden.people().is_empty() && !hidden.hides(7));
        assert!(hidden.take_out(&[]) && !hidden.is_taken_out("Lua"));
    }

    #[test]
    fn a_broken_file_hides_nobody_by_mistake() {
        assert!(decode("no tab\nx\tname\n\n").is_empty());
    }
}
