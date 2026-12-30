use super::room::{Person, Room, Step};

const JOIN: &str = "Falar junto";
const ENTERING: &str = "Entrando…";
const CALL: &str = "Chamada";
const CHOOSE: &str = "Chamar quem?";
const ALONE: &str = "Só você";
const MOST_HEADS: usize = 4;

#[derive(Debug, Clone, Copy, Default, PartialEq, Eq)]
pub struct Look {
    pub is_open: bool,
    pub is_folded: bool,
    pub is_choosing: bool,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Shape {
    Label,
    Folded,
    Full,
}

impl Shape {
    pub fn of(room: &Room, look: Look) -> Self {
        match room.step {
            Step::Inside if look.is_folded => Self::Folded,
            Step::Inside => Self::Full,
            Step::Out | Step::Entering => Self::Label,
        }
    }
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Sign {
    Nothing,
    Muted,
    Silenced,
    Talking,
    Calling,
    Free,
}

impl Sign {
    pub fn picture(self) -> Option<&'static str> {
        match self {
            Self::Muted => Some("call_row_muted"),
            Self::Silenced => Some("call_row_silenced"),
            Self::Free => Some("call_row_call"),
            Self::Nothing | Self::Talking | Self::Calling => None,
        }
    }

    pub fn is_dim(self) -> bool {
        self == Self::Calling
    }
}

/// One line of the list. Without a tip there is nothing to click.
#[derive(Debug, Clone, PartialEq)]
pub struct Row {
    pub person: Person,
    pub sign: Sign,
    pub tip: Option<String>,
}

/// A picture of the block with what its click does.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Button {
    pub picture: &'static str,
    pub tip: &'static str,
}

/// Everything the block shows but its second line, which also follows the scroll.
#[derive(Debug, Clone, PartialEq)]
pub struct Sheet {
    pub shape: Shape,
    pub title: String,
    /// The title only tells something: it is not the way in.
    pub is_quiet: bool,
    pub square: Button,
    pub fold: Button,
    pub sound: Button,
    pub volume: u8,
    pub is_choosing: bool,
    pub rows: Vec<Row>,
    pub heads: Vec<Person>,
}

pub fn is_talking(talking: &[String], nick: &str) -> bool {
    talking.iter().any(|talker| talker == nick)
}

fn square(room: &Room, talking: &[String], is_quiet: bool) -> Button {
    let (picture, tip) = match room.step {
        Step::Out | Step::Entering if is_quiet => ("call_square_waiting", "Entrar na chamada"),
        Step::Out | Step::Entering => ("call_square_out", "Entrar na chamada"),
        Step::Inside if room.is_muted => ("call_square_muted", "Ligar o microfone"),
        Step::Inside if room.me().is_some_and(|me| is_talking(talking, me)) => ("call_square_talking", "Desligar o microfone"),
        Step::Inside => ("call_square_open", "Desligar o microfone"),
    };
    Button { picture, tip }
}

fn rows(room: &Room, talking: &[String], look: Look) -> Vec<Row> {
    if look.is_choosing {
        let free = |person: &Person| Row { tip: Some(format!("Chamar {}", person.nick)), sign: Sign::Free, person: person.clone() };
        return room.free.iter().map(free).collect();
    }
    let me = room.me();
    let people = room.people.iter().map(|talker| {
        let nick = &talker.person.nick;
        let sign = match talker {
            _ if talker.is_silenced => Sign::Silenced,
            _ if talker.is_muted => Sign::Muted,
            _ if is_talking(talking, nick) => Sign::Talking,
            _ => Sign::Nothing,
        };
        let tip = if talker.is_silenced { format!("Voltar a ouvir {nick}") } else { format!("Calar {nick} só para você") };
        Row { person: talker.person.clone(), sign, tip: (me != Some(nick)).then_some(tip) }
    });
    let calling = room.calling.iter().map(|person| Row { person: person.clone(), sign: Sign::Calling, tip: None });
    people.chain(calling).collect()
}

impl Sheet {
    pub fn of(room: &Room, talking: &[String], look: Look, notice: Option<&str>) -> Self {
        let shape = Shape::of(room, look);
        let title = match (room.step, notice) {
            (Step::Inside, _) => CALL,
            (_, Some(notice)) => notice,
            (Step::Entering, None) => ENTERING,
            (Step::Out, None) => JOIN,
        };
        let (picture, tip) = match look {
            Look { is_choosing: true, .. } => ("call_fold_back", "Voltar para a chamada"),
            Look { is_folded: true, .. } => ("call_fold_closed", "Mostrar as pessoas"),
            _ => ("call_fold_open", "Recolher"),
        };
        let is_quiet = room.step == Step::Entering || (room.step == Step::Out && notice.is_some());
        let has_heads = shape == Shape::Label && notice.is_none();
        let sound = if room.has_sound { ("call_sound", "Desligar o som") } else { ("call_sound_off", "Ligar o som") };
        Self {
            shape,
            title: title.to_owned(),
            is_quiet,
            square: square(room, talking, is_quiet),
            fold: Button { picture, tip },
            sound: Button { picture: sound.0, tip: sound.1 },
            volume: if room.has_sound { room.volume.min(100) } else { 0 },
            is_choosing: look.is_choosing,
            rows: if shape == Shape::Full { rows(room, talking, look) } else { Vec::new() },
            heads: room.people.iter().filter(|_| has_heads).take(MOST_HEADS).map(|talker| talker.person.clone()).collect(),
        }
    }
}

/// The second line: the notice of the moment, or who talks without being in sight, or how many they are.
pub fn line(room: &Room, talking: &[String], look: Look, notice: Option<&str>, is_seen: impl Fn(usize) -> bool) -> String {
    if look.is_choosing {
        return CHOOSE.to_owned();
    }
    if let Some(notice) = notice {
        return notice.to_owned();
    }
    let first = room.people.len() - room.others().len();
    let unseen = room.others().iter().enumerate().find(|(index, talker)| {
        !talker.is_silenced && !talker.is_muted && is_talking(talking, &talker.person.nick) && !is_seen(first + index)
    });
    match (unseen, room.people.len()) {
        (Some((_, talker)), _) => format!("{} está falando", talker.person.nick),
        (None, 0 | 1) => ALONE.to_owned(),
        (None, people) => format!("{people} pessoas"),
    }
}

#[cfg(test)]
mod tests {
    use super::super::room::Talker;
    use super::*;

    fn person(nick: &str) -> Person {
        Person { nick: nick.into(), figure: None }
    }

    fn talker(nick: &str) -> Talker {
        Talker { person: person(nick), ..Talker::default() }
    }

    fn inside(people: &[&str]) -> Room {
        Room {
            step: Step::Inside,
            has_sound: true,
            volume: 80,
            people: people.iter().map(|nick| talker(nick)).collect(),
            ..Room::default()
        }
    }

    fn talking(nicks: &[&str]) -> Vec<String> {
        nicks.iter().map(|nick| (*nick).to_owned()).collect()
    }

    #[test]
    fn who_is_out_sees_the_heads_of_those_inside_and_a_notice_takes_their_place() {
        let room = Room { step: Step::Out, ..inside(&["Lua", "Sol", "Mar", "Rio", "Céu"]) };
        let sheet = Sheet::of(&room, &[], Look::default(), None);
        assert_eq!((sheet.shape, sheet.title.as_str(), sheet.heads.len(), sheet.rows.len()), (Shape::Label, JOIN, 4, 0));
        assert_eq!((sheet.is_quiet, sheet.square.picture), (false, "call_square_out"));
        let sheet = Sheet::of(&room, &[], Look::default(), Some("Confirme no launcher"));
        assert_eq!((sheet.title.as_str(), sheet.heads.len()), ("Confirme no launcher", 0));
        assert_eq!((sheet.is_quiet, sheet.square.picture), (true, "call_square_waiting"));
        let sheet = Sheet::of(&Room { step: Step::Entering, ..room }, &[], Look::default(), None);
        assert_eq!((sheet.title.as_str(), sheet.is_quiet), (ENTERING, true));
    }

    #[test]
    fn the_square_tells_the_microphone_and_whether_i_am_heard() {
        let picture = |room: &Room, nicks: &[&str]| Sheet::of(room, &talking(nicks), Look::default(), None).square.picture;
        let open = inside(&["Eu", "Lua"]);
        assert_eq!(picture(&open, &["Lua"]), "call_square_open");
        assert_eq!(picture(&open, &["Eu"]), "call_square_talking");
        assert_eq!(picture(&Room { is_muted: true, ..open }, &["Eu"]), "call_square_muted");
    }

    #[test]
    fn everybody_but_me_can_be_silenced_and_those_called_wait_at_the_end() {
        let mut room = inside(&["Eu", "Lua", "Sol"]);
        room.people[2].is_silenced = true;
        room.calling = vec![person("Mar")];
        let rows = Sheet::of(&room, &talking(&["Lua", "Sol"]), Look::default(), None).rows;
        let told: Vec<_> = rows.iter().map(|row| (row.person.nick.as_str(), row.sign, row.tip.as_deref())).collect();
        assert_eq!(
            told,
            [
                ("Eu", Sign::Nothing, None),
                ("Lua", Sign::Talking, Some("Calar Lua só para você")),
                ("Sol", Sign::Silenced, Some("Voltar a ouvir Sol")),
                ("Mar", Sign::Calling, None),
            ]
        );
    }

    #[test]
    fn choosing_lists_only_who_is_free() {
        let room = Room { free: vec![person("Rio")], ..inside(&["Eu", "Lua"]) };
        let look = Look { is_open: true, is_choosing: true, ..Look::default() };
        let sheet = Sheet::of(&room, &[], look, None);
        assert_eq!((sheet.rows.len(), sheet.rows[0].sign, sheet.fold.tip), (1, Sign::Free, "Voltar para a chamada"));
        assert_eq!(line(&room, &[], look, Some("Som ligado"), |_| true), CHOOSE);
    }

    #[test]
    fn the_second_line_names_only_who_talks_out_of_sight() {
        let room = inside(&["Eu", "Lua", "Sol"]);
        let said = |nicks: &[&str], notice, is_seen: fn(usize) -> bool| line(&room, &talking(nicks), Look::default(), notice, is_seen);
        assert_eq!(said(&["Sol"], None, |_| true), "3 pessoas");
        assert_eq!(said(&["Sol"], None, |row| row != 2), "Sol está falando");
        assert_eq!(said(&["Eu"], None, |_| false), "3 pessoas");
        assert_eq!(said(&["Sol"], Some("Som ligado"), |_| false), "Som ligado");
        assert_eq!(line(&inside(&["Eu"]), &[], Look::default(), None, |_| true), ALONE);
    }

    #[test]
    fn without_sound_the_volume_goes_to_the_floor() {
        let room = Room { has_sound: false, ..inside(&["Eu"]) };
        let sheet = Sheet::of(&room, &[], Look::default(), None);
        assert_eq!((sheet.volume, sheet.sound.tip), (0, "Ligar o som"));
    }
}
