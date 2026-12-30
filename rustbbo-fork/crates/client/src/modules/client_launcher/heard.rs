use std::io::Read;
use std::path::Path;

use assets::image::{Rgba, decode_png_premultiplied};
use serde::Deserialize;

use super::call::{Person as Caller, Room};
use super::locks::Locked;
use super::verdict::Verdict;
use crate::additions::Doing;

const LARGEST_FILE: u64 = 1 << 20;
const LARGEST_SIDE: u32 = 512;

#[derive(Debug, Deserialize)]
#[serde(tag = "tipo", rename_all = "snake_case")]
enum Line {
    Retrato {
        nick: String,
        arquivo: String,
    },
    Tocador {
        aberto: bool,
        #[serde(default)]
        altura: i32,
    },
    Neons {
        pessoas: Vec<Person>,
    },
    Chamada(Room),
    SemChamada,
    Falando {
        nicks: Vec<String>,
    },
    Recado {
        texto: String,
    },
    Convite(Caller),
    Medida(Verdict),
    SemMedida,
    Travas(Locked),
    Sumidos {
        nicks: Vec<String>,
    },
    #[serde(other)]
    Outra,
}

#[derive(Debug, Deserialize)]
struct Person {
    nick: String,
    faz: String,
}

pub enum Heard {
    Here,
    Gone,
    Portrait {
        nick: String,
        image: Rgba,
    },
    /// The launcher plays music, and its player is on the screen or not, with how much of the corner it takes.
    Player {
        is_open: bool,
        height: i32,
    },
    /// Everybody who plays with the launcher now, in any room, and what they are doing.
    Neons(Vec<(String, Doing)>),
    Call(Room),
    /// There is no voice to offer: the phone leaves the bar.
    NoCall,
    Talking(Vec<String>),
    Notice(String),
    Invite(Caller),
    /// The team warned this player, took something from them or took them out.
    Verdict(Verdict),
    /// It was read outside the game or taken back.
    NoVerdict,
    /// What this player cannot use now.
    Locked(Locked),
    /// Everybody the team took out of the screens of who uses the launcher.
    TakenOut(Vec<String>),
}

fn is_plain(file: &str) -> bool {
    !file.starts_with('.') && file.bytes().all(|b| b.is_ascii_alphanumeric() || matches!(b, b'.' | b'-' | b'_'))
}

fn picture(folder: &Path, file: &str) -> Option<Rgba> {
    if !is_plain(file) {
        return None;
    }
    let mut png = Vec::new();
    std::fs::File::open(folder.join(file)).ok()?.take(LARGEST_FILE).read_to_end(&mut png).ok()?;
    let image = decode_png_premultiplied(&png).map_err(|e| log::warn!("a portrait is not valid: {e}")).ok()?;
    (image.width <= LARGEST_SIDE && image.height <= LARGEST_SIDE).then_some(image)
}

pub fn read(line: &str, folder: &Path) -> Option<Heard> {
    match serde_json::from_str(line).ok()? {
        Line::Retrato { nick, arquivo } => Some(Heard::Portrait { image: picture(folder, &arquivo)?, nick }),
        Line::Tocador { aberto, altura } => Some(Heard::Player { is_open: aberto, height: altura }),
        Line::Neons { pessoas } => Some(Heard::Neons(pessoas.into_iter().map(|p| (p.nick, Doing::of(&p.faz))).collect())),
        Line::Chamada(room) => Some(Heard::Call(room)),
        Line::SemChamada => Some(Heard::NoCall),
        Line::Falando { nicks } => Some(Heard::Talking(nicks)),
        Line::Recado { texto } => Some(Heard::Notice(texto)),
        Line::Convite(caller) => Some(Heard::Invite(caller)),
        Line::Medida(verdict) => Some(Heard::Verdict(verdict)),
        Line::SemMedida => Some(Heard::NoVerdict),
        Line::Travas(locked) => Some(Heard::Locked(locked)),
        Line::Sumidos { nicks } => Some(Heard::TakenOut(nicks)),
        Line::Outra => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const ICON: &[u8] = include_bytes!("../../../branding/radio.png");

    #[test]
    fn a_portrait_comes_ready_from_its_own_folder_only() {
        let folder = std::env::temp_dir().join(format!("habbostuff-portraits-{}", std::process::id()));
        std::fs::create_dir_all(&folder).expect("a folder");
        std::fs::write(folder.join("lua-2x.png"), ICON).expect("a file");
        let heard = |file: &str| read(&format!(r#"{{"tipo":"retrato","nick":"Lua","arquivo":"{file}"}}"#), &folder);
        assert!(matches!(heard("lua-2x.png"), Some(Heard::Portrait { nick, image }) if nick == "Lua" && image.width == 38));
        for file in ["../lua-2x.png", "/etc/hosts", ".", "", "outro.png"] {
            assert!(heard(file).is_none(), "{file}");
        }
        std::fs::remove_dir_all(&folder).expect("removed");
    }

    #[test]
    fn the_neons_come_all_at_once() {
        let line = r#"{"tipo":"neons","pessoas":[{"nick":",Lua","faz":"musica"},{"nick":"Sol","faz":"launcher"}]}"#;
        let Some(Heard::Neons(people)) = read(line, Path::new("")) else { panic!("no neons") };
        assert_eq!(people, [(",Lua".to_owned(), Doing::Music), ("Sol".to_owned(), Doing::Playing)]);
        assert!(matches!(read(r#"{"tipo":"neons","pessoas":[]}"#, Path::new("")), Some(Heard::Neons(people)) if people.is_empty()));
    }

    #[test]
    fn the_player_opens_and_closes() {
        let heard = |line: &str| read(line, Path::new(""));
        assert!(matches!(heard(r#"{"tipo":"tocador","aberto":true,"altura":302}"#), Some(Heard::Player { is_open: true, height: 302 })));
        assert!(matches!(heard(r#"{"tipo":"tocador","aberto":true}"#), Some(Heard::Player { is_open: true, height: 0 })));
        assert!(matches!(heard(r#"{"tipo":"tocador","aberto":false}"#), Some(Heard::Player { is_open: false, .. })));
        assert!(heard(r#"{"tipo":"novidade"}"#).is_none() && heard("nada").is_none());
    }

    #[test]
    fn what_the_team_decided_comes_ready_to_read() {
        let heard = |line: &str| read(line, Path::new(""));
        let line = r#"{"tipo":"medida","id":7,"titulo":"Seu acesso está parado","volta":"Volta sozinho.","motivo":"Ofensa","recado":null,"nota":"Só aqui.","fecha_em":20}"#;
        let Some(Heard::Verdict(verdict)) = heard(line) else { panic!("no verdict") };
        assert_eq!((verdict.id, verdict.closes_in, verdict.message), (7, Some(20), None));
        assert!(matches!(heard(r#"{"tipo":"sem_medida"}"#), Some(Heard::NoVerdict)));
        assert!(matches!(heard(r#"{"tipo":"sumidos","nicks":["Lua"]}"#), Some(Heard::TakenOut(nicks)) if nicks == ["Lua"]));
        let locked = heard(r#"{"tipo":"travas","chamada":"Volta 29/12, 22:05","musica":null}"#);
        assert!(matches!(locked, Some(Heard::Locked(Locked { call: Some(back), music: None })) if back == "Volta 29/12, 22:05"));
    }

    #[test]
    fn the_call_comes_whole_and_who_talks_comes_apart() {
        let heard = |line: &str| read(line, Path::new(""));
        let line = r#"{"tipo":"chamada","passo":"dentro","mudo":true,"som":true,"volume":80,
            "pessoas":[{"nick":"Sol","visual":"hd-1","mudo":true,"calado":false},{"nick":"Lua","visual":null,"mudo":false,"calado":true}],
            "chamando":[{"nick":"Mar","visual":null}],"livres":[{"nick":"Rio","visual":"hd-2"}]}"#;
        let Some(Heard::Call(room)) = heard(line) else { panic!("no call") };
        assert_eq!((room.is_inside(), room.me(), room.volume, room.people.len()), (true, Some("Sol"), 80, 2));
        assert_eq!((room.people[1].is_silenced, room.people[0].person.figure.as_deref()), (true, Some("hd-1")));
        assert_eq!((room.calling[0].nick.as_str(), room.free[0].nick.as_str()), ("Mar", "Rio"));
        assert!(matches!(heard(r#"{"tipo":"sem_chamada"}"#), Some(Heard::NoCall)));
        assert!(matches!(heard(r#"{"tipo":"falando","nicks":["Lua"]}"#), Some(Heard::Talking(nicks)) if nicks == ["Lua"]));
        assert!(matches!(heard(r#"{"tipo":"recado","texto":"Lua entrou"}"#), Some(Heard::Notice(text)) if text == "Lua entrou"));
        assert!(matches!(heard(r#"{"tipo":"convite","nick":"Lua","visual":null}"#), Some(Heard::Invite(caller)) if caller.nick == "Lua"));
    }
}
