//! HabboStuff: the call of the group. The launcher has the microphone and the sound and shows nothing; everything that is seen and
//! clicked is here: the block at the left, the invite at the right, the phone of the bar and one entry in the menu of a person.

mod faces;
mod invite;
mod motion;
mod panel;
mod room;
mod sheet;

pub use self::motion::solid;
pub use self::room::{Order, Person, Room};

use self::invite::{Answer, Invite};
use self::panel::{CallPanel, Touch};
use self::room::Step;
use self::sheet::{Look, Row, Sheet, line};
use crate::additions::{CALL, CALL_ICON, ToolbarAddition};
use crate::host::{Ctx, Event, Frame, State};

const TIP: &str = "Chamada";
const CALL_LABEL: &str = "Chamar";
const SILENCE_LABEL: &str = "Calar na chamada";
const HEAR_LABEL: &str = "Ouvir na chamada";
const TOP: i32 = 4;
const BELOW_PLAYER: i32 = 5;
const NOTICE_LASTS: f64 = 3.5;
/// The second press of a double click must not open the microphone.
const MICROPHONE_WAITS: f64 = 0.6;
/// While the volume is dragged the launcher hears it at most this often.
const VOLUME_EVERY: f64 = 0.05;

struct Notice {
    text: String,
    until: f64,
}

#[derive(Default)]
pub struct Call {
    room: Option<Room>,
    talking: Vec<String>,
    look: Look,
    notice: Option<Notice>,
    entered: f64,
    volume: Option<u8>,
    volume_told: f64,
    panel: Option<CallPanel>,
    invite: Option<Invite>,
    player_height: i32,
    seen_scroll: i32,
    is_stale: bool,
}

impl Call {
    pub fn hear(&mut self, state: &mut State, room: Room, now: f64) {
        let before = self.room.as_ref().map_or(Step::Out, |room| room.step);
        let volume = self.room.as_ref().filter(|_| self.is_sliding()).map(|room| (room.volume, room.has_sound));
        match (before, room.step) {
            (Step::Out, Step::Entering) => self.look = Look { is_open: true, ..Look::default() },
            (Step::Out | Step::Entering, Step::Inside) => {
                self.look = Look { is_open: true, ..Look::default() };
                self.notice = None;
                self.entered = now;
                self.decline(state);
            }
            (Step::Inside | Step::Entering, Step::Out) => {
                self.look = Look { is_open: self.look.is_open, ..Look::default() };
                self.notice = None;
                self.talking.clear();
            }
            _ => {}
        }
        let room = self.room.insert(room);
        if let Some((volume, has_sound)) = volume {
            (room.volume, room.has_sound) = (volume, has_sound);
        }
        self.refresh(state);
    }

    pub fn hear_talking(&mut self, nicks: Vec<String>) {
        self.talking = nicks;
        self.is_stale = true;
    }

    pub fn notify(&mut self, state: &mut State, text: String, now: f64) {
        self.notice = Some(Notice { text, until: now + NOTICE_LASTS });
        self.look.is_open = true;
        self.refresh(state);
    }

    /// Whoever is hidden on this screen does not reach it by calling either.
    pub fn invite(&mut self, ctx: &mut Ctx, person: &Person) {
        let hidden = &ctx.state.hidden;
        let is_hidden = hidden.is_taken_out(&person.nick) || hidden.people().iter().any(|hidden| hidden.name == person.nick);
        if is_hidden || self.room.as_ref().is_none_or(Room::is_inside) {
            return;
        }
        self.decline(ctx.state);
        self.invite = Invite::open(ctx, person);
    }

    /// The music player stands over this corner: the block goes right below it.
    pub fn stand_below(&mut self, player_height: i32) {
        self.player_height = player_height.max(0);
    }

    pub fn hang_up(&mut self, state: &mut State) {
        self.decline(state);
        state.additions.toolbar.set_call(None);
        state.additions.menu.set_call(None);
        *self = Self::default();
    }

    pub fn toggle(&mut self, state: &mut State) {
        self.look.is_open = !self.look.is_open;
        self.look.is_choosing = false;
        self.refresh(state);
    }

    /// What the menu of this person offers, with the order that it gives.
    pub fn offer(&self, nick: &str) -> Option<(&'static str, Order)> {
        let room = self.room.as_ref()?;
        if let Some(talker) = room.others().iter().find(|talker| talker.person.nick == nick) {
            let label = if talker.is_silenced { HEAR_LABEL } else { SILENCE_LABEL };
            let order = Order::Calar { nick: nick.to_owned(), sim: !talker.is_silenced };
            return room.is_inside().then_some((label, order));
        }
        let is_free = room.free.iter().any(|person| person.nick == nick);
        is_free.then(|| (CALL_LABEL, Order::Chamar { nick: nick.to_owned() }))
    }

    pub fn choose(&mut self, state: &mut State, nick: &str, now: f64) -> Option<Order> {
        let (_, order) = self.offer(nick)?;
        if let Order::Calar { nick, sim } = &order {
            self.notify(state, silenced(nick, *sim), now);
        } else {
            self.look = Look { is_open: true, ..Look::default() };
            self.refresh(state);
        }
        Some(order)
    }

    pub fn event(&mut self, ctx: &mut Ctx, event: &Event) -> Option<Order> {
        if let Some(answer) = self.invite.as_mut().and_then(|invite| invite.event(ctx.state, event)) {
            self.decline(ctx.state);
            return (answer == Answer::Accept).then_some(Order::Entrar);
        }
        let touch = self.panel.as_mut()?.event(ctx.state, event)?;
        let now = ctx.time();
        self.touch(ctx.state, touch, now)
    }

    fn touch(&mut self, state: &mut State, touch: Touch, now: f64) -> Option<Order> {
        let room = self.room.as_mut()?;
        match touch {
            Touch::Enter => return (room.step == Step::Out).then_some(Order::Entrar),
            Touch::Microphone => {
                let is_ready = room.is_inside() && now - self.entered >= MICROPHONE_WAITS;
                return is_ready.then_some(Order::Microfone { ligado: room.is_muted });
            }
            Touch::Leave => return Some(Order::Sair),
            Touch::Fold if self.look.is_choosing => self.look.is_choosing = false,
            Touch::Fold => self.look.is_folded = !self.look.is_folded,
            Touch::Choose => self.look.is_choosing = !self.look.is_choosing,
            Touch::Sound => {
                let ligado = !room.has_sound;
                self.notify(state, if ligado { "Som ligado" } else { "Você não ouve ninguém" }.to_owned(), now);
                return Some(Order::Som { ligado });
            }
            Touch::Row(index) => {
                let sheet = Sheet::of(room, &self.talking, self.look, None);
                let Row { person, tip, .. } = sheet.rows.get(index)?;
                tip.as_ref()?;
                return self.choose(state, &person.nick, now);
            }
            Touch::Volume(volume) => {
                let had_sound = room.has_sound;
                (room.volume, room.has_sound) = (volume, volume > 0);
                self.is_stale |= had_sound != room.has_sound;
                self.volume = Some(volume);
                if let Some(panel) = &mut self.panel {
                    panel.set_volume(volume);
                }
                return None;
            }
            Touch::VolumeLeft => return self.volume.take().map(|volume| Order::Volume { volume }),
        }
        self.refresh(state);
        None
    }

    fn is_sliding(&self) -> bool {
        self.panel.as_ref().is_some_and(CallPanel::is_sliding)
    }

    /// The volume being dragged, now and then.
    pub fn update(&mut self, now: f64) -> Option<Order> {
        if now - self.volume_told < VOLUME_EVERY {
            return None;
        }
        let volume = self.volume.take()?;
        self.volume_told = now;
        Some(Order::Volume { volume })
    }

    fn decline(&mut self, state: &mut State) {
        if let Some(invite) = self.invite.take() {
            invite.close(state);
        }
    }

    fn refresh(&mut self, state: &mut State) {
        self.is_stale = true;
        state.additions.toolbar.set_call(self.room.as_ref().map(|room| button(room, self.look)));
    }

    pub fn top(&self) -> i32 {
        if self.player_height > 0 { TOP + self.player_height + BELOW_PLAYER } else { TOP }
    }

    pub fn draw(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        let now = ctx.time();
        if self.invite.as_ref().is_some_and(|invite| invite.is_over(now)) {
            self.decline(ctx.state);
        }
        if let Some(invite) = &mut self.invite {
            invite.draw(ctx, frame);
        }
        if self.notice.as_ref().is_some_and(|notice| now >= notice.until) {
            self.notice = None;
            self.is_stale = true;
        }
        let Some(room) = self.room.as_ref().filter(|_| self.look.is_open) else {
            self.panel = None;
            return;
        };
        if self.panel.is_none() {
            self.panel = CallPanel::open(ctx);
            self.is_stale = true;
        }
        let top = self.top();
        let Some(panel) = &mut self.panel else { return };
        let notice = self.notice.as_ref().map(|notice| notice.text.as_str());
        if self.is_stale {
            panel.write(ctx.state, &Sheet::of(room, &self.talking, self.look, notice));
        }
        let scroll = panel.scroll();
        if std::mem::take(&mut self.is_stale) || scroll != self.seen_scroll {
            self.seen_scroll = scroll;
            let is_folded = self.look.is_folded;
            let said = line(room, &self.talking, self.look, notice, |row| !is_folded && panel.sees(row));
            panel.say(&said);
        }
        panel.draw(ctx, frame, top);
    }
}

fn silenced(nick: &str, is_silenced: bool) -> String {
    if is_silenced { format!("Você não ouve {nick}") } else { format!("Você ouve {nick} de novo") }
}

/// The phone of the bar: lit while the block is on the screen or the call goes on, and with how many there are while the block is closed.
fn button(room: &Room, look: Look) -> ToolbarAddition {
    let count = if look.is_open { 0 } else { room.people.len() as u32 };
    ToolbarAddition { id: CALL, image: CALL_ICON.into(), tip: TIP.into(), count, is_active: look.is_open || room.is_inside() }
}

#[cfg(test)]
mod tests {
    use super::room::Talker;
    use super::*;

    fn person(nick: &str) -> Person {
        Person { nick: nick.into(), figure: None }
    }

    fn room(step: Step) -> Room {
        let talker = |nick, is_silenced| Talker { person: person(nick), is_silenced, ..Talker::default() };
        Room { step, people: vec![talker("Lua", false), talker("Sol", true)], free: vec![person("Mar")], ..Room::default() }
    }

    #[test]
    fn the_menu_calls_who_is_free_and_silences_who_is_in_the_same_call() {
        let offer = |step, nick: &str| Call { room: Some(room(step)), ..Call::default() }.offer(nick);
        assert_eq!(offer(Step::Out, "Mar"), Some((CALL_LABEL, Order::Chamar { nick: "Mar".into() })));
        assert_eq!(offer(Step::Inside, "Sol"), Some((HEAR_LABEL, Order::Calar { nick: "Sol".into(), sim: false })));
        assert_eq!(offer(Step::Out, "Sol"), None, "nobody is silenced from outside");
        assert_eq!(offer(Step::Inside, "Lua"), None, "the first one is the player");
        assert_eq!(offer(Step::Out, "Visita"), None, "only who has the launcher");
        assert_eq!(Call::default().offer("Mar"), None);
    }

    #[test]
    fn the_phone_counts_only_while_the_block_is_closed() {
        let open = Look { is_open: true, ..Look::default() };
        let told = |step, look| {
            let button = button(&room(step), look);
            (button.count, button.is_active)
        };
        assert_eq!(told(Step::Out, Look::default()), (2, false));
        assert_eq!(told(Step::Out, open), (0, true));
        assert_eq!(told(Step::Inside, Look::default()), (2, true));
    }

    #[test]
    fn the_block_stands_below_the_player() {
        let mut call = Call::default();
        assert_eq!(call.top(), 4);
        call.stand_below(29);
        assert_eq!(call.top(), 38);
        call.stand_below(0);
        assert_eq!(call.top(), 4);
    }

    #[test]
    fn a_dragged_volume_is_told_now_and_then() {
        let mut call = Call { volume: Some(40), volume_told: 10.0, ..Call::default() };
        assert_eq!(call.update(10.01), None);
        assert_eq!(call.update(10.06), Some(Order::Volume { volume: 40 }));
        assert_eq!(call.update(11.0), None);
    }
}
