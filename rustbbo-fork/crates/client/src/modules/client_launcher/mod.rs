//! HabboStuff: tells the launcher which room this is and who is in it, through a channel only this
//! computer sees, and shows what it answers: the portrait of who is selected, whether its music player is open, the neon of who else
//! plays with it, the call of the group and what the team of the launcher decided about the player.
//! Everything is handed to other threads: the game never waits for the launcher.

mod call;
mod channel;
mod heard;
mod locks;
mod verdict;
mod views;

use framework::{Manifest, Module, ModuleDef};
use proto::messages::{RoomUnit, UnitKind};
use serde::Serialize;

use self::call::{Call, Order};
use self::channel::Channel;
use self::heard::Heard;
use self::locks::{Locks, Part};
use self::verdict::{Notice, Outcome};
use crate::additions::{AdditionUse, CALL, MenuOwner, RADIO, RADIO_ICON, ToolbarAddition, adopt_launcher_pictures, menu_label};
use crate::engine::pick::Target;
use crate::host::{Client, Ctx, Event, Exit, Frame, State};

const PLACE: &str = "HABBOSTUFF_CANAL";
const LOOK_EVERY: f32 = 0.5;
const PAGE_LABEL: &str = "Ver HabboStuff";
const PLAYER_TIP: &str = "Ouvir junto";
const LARGEST_SCALE: f32 = 4.0;
const TOP: i32 = 4;

#[derive(Debug, Clone, Default, PartialEq, Serialize)]
struct Seen {
    dentro: bool,
    sala: Option<i32>,
    quarto: Option<String>,
    dono: Option<String>,
    eu: Option<String>,
    nicks: Vec<String>,
    /// Those of them that are not seen on this screen.
    escondidos: Vec<String>,
}

/// One line of the channel.
#[derive(Debug, Serialize)]
#[serde(tag = "tipo", rename_all = "snake_case")]
enum Told<'a> {
    Sala(&'a Seen),
    Quem {
        nick: &'a str,
        escala: u32,
    },
    Pagina {
        nick: &'a str,
    },
    /// The button of the bar was pressed: the player opens or closes.
    Tocador,
    Chamada(&'a Order),
    /// The window with what the team decided was closed.
    Entendi {
        id: u32,
    },
}

impl Told<'_> {
    fn line(&self) -> Option<String> {
        serde_json::to_string(self).ok()
    }
}

#[derive(Default)]
pub struct Launcher {
    channel: Option<Channel>,
    told: Option<Seen>,
    waited: f32,
    is_heard: bool,
    asked: Option<String>,
    call: Call,
    /// What the menu of the selected person offers about the call.
    offered: Option<&'static str>,
    /// The launcher plays music, and its player is on the screen or not, with its height.
    player: Option<(bool, i32)>,
    locks: Locks,
    notice: Option<Notice>,
}

impl ModuleDef<Client> for Launcher {
    const MANIFEST: Manifest = Manifest::new("client_launcher")
        .views(views::VIEWS)
        .describe("Talks with the HabboStuff launcher: the room goes, the portraits, the music and the call come")
        .autoload(17)
        .layer(120);
}

/// Which room this is, its name, its owner and who plays.
fn place(state: &State) -> (Option<i32>, Option<&str>, Option<&str>, Option<&str>) {
    let known = |text: &'_ String| !text.is_empty();
    let room = state.room.as_ref();
    let details = room.and_then(|room| room.details.as_ref());
    let name = details.map(|details| &details.name).filter(|name| known(name));
    let owner = details.filter(|details| details.show_owner).map(|details| &details.owner_name).filter(|name| known(name));
    (room.map(|room| room.room_id), name.map(String::as_str), owner.map(String::as_str), state.me.as_ref().map(|me| me.name.as_str()))
}

fn users(state: &State) -> impl Iterator<Item = &RoomUnit> {
    state.units.map.values().map(|unit| &unit.info).filter(|info| info.kind == UnitKind::User)
}

fn hidden(state: &State) -> impl Iterator<Item = &RoomUnit> {
    state.units.map.values().filter(|unit| unit.is_hidden).map(|unit| &unit.info)
}

/// The same people as in the last look: compared without copying a single name.
fn is_told(state: &State, told: &Seen) -> bool {
    if place(state) != (told.sala, told.quarto.as_deref(), told.dono.as_deref(), told.eu.as_deref()) {
        return false;
    }
    told.sala.is_none()
        || (users(state).count() == told.nicks.len()
            && users(state).all(|info| told.nicks.contains(&info.name))
            && hidden(state).count() == told.escondidos.len()
            && hidden(state).all(|info| told.escondidos.contains(&info.name)))
}

fn seen(state: &State) -> Seen {
    let (sala, quarto, dono, eu) = place(state);
    let mut people: Vec<_> = users(state).filter(|_| sala.is_some()).collect();
    people.sort_by_key(|info| info.index);
    Seen {
        dentro: sala.is_some(),
        sala,
        quarto: quarto.map(Into::into),
        dono: dono.map(Into::into),
        eu: eu.map(Into::into),
        nicks: people.into_iter().map(|info| info.name.clone()).collect(),
        escondidos: hidden(state).filter(|_| sala.is_some()).map(|info| info.name.clone()).collect(),
    }
}

/// The button of the bar: its light is on while the player is on the screen.
fn button(is_open: bool) -> ToolbarAddition {
    ToolbarAddition { id: RADIO, image: RADIO_ICON.into(), tip: PLAYER_TIP.into(), count: 0, is_active: is_open }
}

fn nick_of(state: &State, index: i32) -> Option<&str> {
    state.units.get(index).filter(|unit| unit.info.kind == UnitKind::User).map(|unit| unit.info.name.as_str())
}

impl Launcher {
    fn say(&self, told: &Told) {
        if let Some((channel, line)) = self.channel.as_ref().zip(told.line()) {
            channel.say(line);
        }
    }

    fn listen(&mut self, ctx: &mut Ctx) {
        let now = ctx.time();
        while let Some(heard) = self.channel.as_ref().and_then(Channel::heard) {
            let state = &mut *ctx.state;
            match heard {
                Heard::Here => {
                    self.is_heard = true;
                }
                Heard::Gone => self.lose(state),
                Heard::Portrait { nick, image } if self.asked.as_ref() == Some(&nick) => {
                    state.additions.portrait.hang(&mut state.assets, nick, image);
                }
                Heard::Portrait { .. } => {}
                Heard::Player { is_open, height } => {
                    self.player = Some((is_open, height));
                    self.arrange(state);
                }
                Heard::Call(_) if self.locks.has(Part::Call) => {}
                Heard::Call(room) => self.call.hear(state, room, now),
                Heard::NoCall => {
                    self.call.hang_up(state);
                    self.arrange(state);
                }
                Heard::Locked(locked) => {
                    let had_lock = self.locks.has(Part::Call);
                    if self.locks.hear(locked) {
                        if had_lock != self.locks.has(Part::Call) {
                            self.call.hang_up(state);
                        }
                        self.arrange(state);
                    }
                }
                Heard::Verdict(verdict) => {
                    if self.notice.as_ref().is_none_or(|notice| !notice.is_of(verdict.id)) {
                        self.notice = Some(Notice::new(verdict, now));
                    }
                }
                Heard::NoVerdict => self.notice = None,
                Heard::TakenOut(nicks) => Self::take_out(ctx, &nicks),
                Heard::Talking(nicks) => self.call.hear_talking(nicks),
                Heard::Notice(text) => self.call.notify(state, text, now),
                Heard::Invite(person) => self.call.invite(ctx, &person),
                Heard::Neons(people) => {
                    state.additions.neons.show(&mut state.assets, people);
                    state.additions.neons.light(&mut state.units);
                }
            }
        }
    }

    /// The two buttons of the bar and the corner of the call follow what is locked and what is open.
    fn arrange(&mut self, state: &mut State) {
        let has_music = !self.locks.has(Part::Music);
        let radio = self.player.map(|(is_open, _)| if has_music { button(is_open) } else { Part::Music.button() });
        state.additions.toolbar.set_radio(radio);
        if self.locks.has(Part::Call) {
            state.additions.toolbar.set_call(Some(Part::Call.button()));
        }
        self.call.stand_below(match self.player {
            _ if self.locks.is_shown(Part::Music) => locks::HEIGHT,
            Some((true, height)) => height,
            _ => 0,
        });
    }

    fn take_out(ctx: &mut Ctx, nicks: &[String]) {
        let state = &mut *ctx.state;
        if !state.hidden.take_out(nicks) {
            return;
        }
        state.units.mark_hidden(&state.hidden, state.me.as_ref().map(|me| me.id));
        let is_gone = matches!(state.selected, Some(Target::Unit(index)) if state.units.get(index).is_some_and(|unit| unit.is_hidden));
        if is_gone {
            state.selected = None;
            ctx.emit(Event::Selected(None));
        }
    }

    fn close_game(state: &mut State) {
        state.exit = Some(Exit::Quit);
    }

    fn lose(&mut self, state: &mut State) {
        self.is_heard = false;
        self.asked = None;
        self.offered = None;
        self.player = None;
        self.locks = Locks::default();
        // The launcher tells the rest again when it comes back, but closing it does not stop the seconds.
        self.notice.take_if(|notice| !notice.closes_the_game());
        self.call.hang_up(state);
        self.call.stand_below(0);
        state.additions.toolbar.set_radio(None);
        state.additions.menu.set_page(None);
        state.additions.portrait.take_down(&mut state.assets);
        state.additions.neons.put_out();
        state.additions.neons.light(&mut state.units);
    }

    /// Writes in the menu of this person what the call offers now, if it is not there yet.
    fn offer_call(&mut self, ctx: &mut Ctx, index: i32, is_new: bool) {
        let state = &mut *ctx.state;
        let offered = nick_of(state, index).and_then(|nick| self.call.offer(nick)).map(|(label, _)| label);
        if !is_new && offered == self.offered {
            return;
        }
        self.offered = offered;
        let owner = MenuOwner::Unit(index);
        let Some(boot) = state.boot.clone() else { return };
        let label = offered.map(|label| (owner, menu_label(&boot.content.ui, &mut state.text, label.into())));
        state.additions.menu.set_call(label);
        ctx.emit(Event::Addition(AdditionUse::MenuChanged(owner)));
    }

    fn order(&self, order: Option<Order>) {
        if let Some(order) = &order {
            self.say(&Told::Chamada(order));
        }
    }

    fn ask_about(&mut self, ctx: &mut Ctx, index: i32) {
        let state = &mut *ctx.state;
        let Some(nick) = nick_of(state, index).map(str::to_owned) else { return state.additions.menu.set_page(None) };
        if let Some(boot) = state.boot.clone() {
            let owner = MenuOwner::Unit(index);
            let label = menu_label(&boot.content.ui, &mut state.text, PAGE_LABEL.into());
            state.additions.menu.set_page(Some((owner, label)));
            ctx.emit(Event::Addition(AdditionUse::MenuChanged(owner)));
        }
        let state = &mut *ctx.state;
        if state.additions.portrait.is_of(&nick) {
            return;
        }
        state.additions.portrait.take_down(&mut state.assets);
        let escala = state.screen.zoom.factor().ceil().min(LARGEST_SCALE) as u32;
        self.say(&Told::Quem { nick: &nick, escala });
        self.asked = Some(nick);
    }
}

impl Module<Client> for Launcher {
    fn load(&mut self, ctx: &mut Ctx) {
        self.channel = std::env::var_os(PLACE).and_then(|place| Channel::open(place.into()));
        if self.channel.is_some() {
            adopt_launcher_pictures(&mut ctx.state.assets);
        }
    }

    fn event(&mut self, ctx: &mut Ctx, event: &Event) {
        match self.notice.as_mut().and_then(|notice| notice.event(ctx, event)) {
            Some(Outcome::CloseGame) => Self::close_game(ctx.state),
            Some(Outcome::Read(id)) => {
                self.notice = None;
                self.say(&Told::Entendi { id });
                return;
            }
            None => {}
        }
        if !self.is_heard {
            return;
        }
        self.locks.event(ctx, event);
        match *event {
            Event::Addition(AdditionUse::Icon(RADIO)) if self.locks.press(Part::Music) => self.arrange(ctx.state),
            Event::Addition(AdditionUse::Icon(CALL)) if self.locks.press(Part::Call) => {}
            Event::Selected(Some(Target::Unit(index))) => {
                self.ask_about(ctx, index);
                self.offer_call(ctx, index, true);
            }
            Event::Addition(AdditionUse::Icon(RADIO)) => self.say(&Told::Tocador),
            Event::Addition(AdditionUse::Icon(CALL)) => self.call.toggle(ctx.state),
            Event::Addition(AdditionUse::MenuCall(index)) => {
                let now = ctx.time();
                let Some(nick) = nick_of(ctx.state, index).map(str::to_owned) else { return };
                let order = self.call.choose(ctx.state, &nick, now);
                self.order(order);
            }
            Event::Addition(AdditionUse::MenuPage(index)) => {
                if let Some(nick) = nick_of(ctx.state, index) {
                    self.say(&Told::Pagina { nick });
                }
            }
            _ => {
                let order = self.call.event(ctx, event);
                self.order(order);
            }
        }
    }

    fn update(&mut self, ctx: &mut Ctx, dt: f32) {
        self.listen(ctx);
        if self.notice.as_ref().is_some_and(|notice| notice.is_over(ctx.time())) {
            Self::close_game(ctx.state);
        }
        let order = self.call.update(ctx.time());
        self.order(order);
        if let Some(Target::Unit(index)) = ctx.state.selected {
            self.offer_call(ctx, index, false);
        }
        self.waited += dt;
        let Some(channel) = self.channel.as_ref().filter(|_| self.waited >= LOOK_EVERY) else { return };
        self.waited = 0.0;
        // Who has just come in gets a neon too.
        ctx.state.additions.neons.light(&mut ctx.state.units);
        if self.told.as_ref().is_none_or(|told| !is_told(ctx.state, told)) {
            let seen = seen(ctx.state);
            // A full channel hears it on the next look.
            if Told::Sala(&seen).line().is_some_and(|line| channel.place(line)) {
                self.told = Some(seen);
            }
        }
    }

    fn draw(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        self.call.draw(ctx, frame);
        let top = if self.locks.is_shown(Part::Music) { TOP } else { self.call.top() };
        self.locks.draw(ctx, frame, top);
        if let Some(notice) = &mut self.notice {
            notice.draw(ctx, frame);
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_lines_are_those_the_launcher_reads() {
        let seen = Seen {
            dentro: true,
            sala: Some(9),
            quarto: Some("Cafezinho".into()),
            dono: None,
            eu: Some(",Sol".into()),
            nicks: vec!["Lua".into(), ",Sol".into()],
            escondidos: vec!["Lua".into()],
        };
        let line = r#"{"tipo":"sala","dentro":true,"sala":9,"quarto":"Cafezinho","dono":null,"eu":",Sol","nicks":["Lua",",Sol"],"escondidos":["Lua"]}"#;
        assert_eq!(Told::Sala(&seen).line().expect("a line"), line);
        for (told, line) in [
            (Told::Quem { nick: "Lua", escala: 2 }, r#"{"tipo":"quem","nick":"Lua","escala":2}"#),
            (Told::Pagina { nick: "Lua" }, r#"{"tipo":"pagina","nick":"Lua"}"#),
            (Told::Tocador, r#"{"tipo":"tocador"}"#),
            (Told::Entendi { id: 12 }, r#"{"tipo":"entendi","id":12}"#),
            (Told::Chamada(&Order::Entrar), r#"{"tipo":"chamada","faz":"entrar"}"#),
            (Told::Chamada(&Order::Sair), r#"{"tipo":"chamada","faz":"sair"}"#),
            (Told::Chamada(&Order::Microfone { ligado: true }), r#"{"tipo":"chamada","faz":"microfone","ligado":true}"#),
            (Told::Chamada(&Order::Som { ligado: false }), r#"{"tipo":"chamada","faz":"som","ligado":false}"#),
            (Told::Chamada(&Order::Volume { volume: 40 }), r#"{"tipo":"chamada","faz":"volume","volume":40}"#),
            (Told::Chamada(&Order::Calar { nick: "Lua".into(), sim: true }), r#"{"tipo":"chamada","faz":"calar","nick":"Lua","sim":true}"#),
            (Told::Chamada(&Order::Chamar { nick: "Mar".into() }), r#"{"tipo":"chamada","faz":"chamar","nick":"Mar"}"#),
        ] {
            assert_eq!(told.line().expect("a line"), line);
        }
    }
}
