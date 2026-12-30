use avatar::figure::FigureEntry;
use render::Quad;

use super::faces::{Portraits, figure_of};
use super::motion::solid;
use super::room::Person;
use crate::engine::extensions::Extension;
use crate::host::{Ctx, Event, Frame, State};
use crate::windows::extension_panel::ExtensionPanel;
use crate::windows::view_panel::has;

const VIEW: &str = "call_invite";
const NAME: &str = "invite_name";
const HEAD: &str = "invite_head";
const TIME: &str = "invite_time";
const ACCEPT: &str = "invite_accept";
const DECLINE: &str = "invite_decline";
/// The launcher stops calling after the same time.
const LASTS: f64 = 30.0;
const TIME_SIZE: (i32, i32) = (186, 2);
const TIME_COLOR: u32 = 0x7F_DCFF;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Answer {
    Accept,
    Decline,
}

impl Answer {
    fn of(path: &[String]) -> Option<Self> {
        match path {
            _ if has(path, ACCEPT) => Some(Self::Accept),
            _ if has(path, DECLINE) => Some(Self::Decline),
            _ => None,
        }
    }
}

pub struct Invite {
    notice: ExtensionPanel,
    portraits: Portraits,
    figure: Vec<FigureEntry>,
    since: f64,
    face: Vec<Quad>,
    time: Vec<Quad>,
}

fn time_left(since: f64, now: f64) -> i32 {
    let part = 1.0 - (now - since) / LASTS;
    (f64::from(TIME_SIZE.0) * part.clamp(0.0, 1.0)).round() as i32
}

impl Invite {
    pub fn open(ctx: &mut Ctx, person: &Person) -> Option<Self> {
        let slot = ctx.state.extensions.slot_below_currencies();
        let mut notice = ExtensionPanel::open(ctx, VIEW, Extension::CallInvite)?.in_slot(slot);
        if let Some(name) = notice.panel.window.node_mut(NAME) {
            name.caption.clone_from(&person.nick);
        }
        let figure = figure_of(ctx.state, person);
        Some(Self { notice, portraits: Portraits::default(), figure, since: ctx.time(), face: Vec::new(), time: Vec::new() })
    }

    pub fn is_over(&self, now: f64) -> bool {
        now - self.since >= LASTS
    }

    pub fn event(&mut self, state: &State, event: &Event) -> Option<Answer> {
        Answer::of(&self.notice.panel.clicked(&state.ui, event)?)
    }

    pub fn close(self, state: &mut State) {
        self.notice.close(state);
    }

    pub fn draw(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        let left = time_left(self.since, ctx.time());
        self.face.clear();
        self.face.extend(self.portraits.face(ctx.state, &self.figure, |crop| crop));
        self.time.clear();
        self.time.push(solid(ctx.state.text.white, (0, 0), (left, TIME_SIZE.1), TIME_COLOR, u8::MAX));
        self.notice.draw_with(ctx, frame, &[(HEAD, &self.face), (TIME, &self.time)]);
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_bar_ends_with_the_invite() {
        assert_eq!((time_left(10.0, 10.0), time_left(10.0, 25.0), time_left(10.0, 99.0)), (186, 93, 0));
    }

    #[test]
    fn only_the_two_buttons_answer() {
        let path = |names: &[&str]| names.iter().map(|name| (*name).to_owned()).collect::<Vec<_>>();
        assert_eq!(Answer::of(&path(&["call_invite", "invite_accept"])), Some(Answer::Accept));
        assert_eq!(Answer::of(&path(&["call_invite", "invite_decline", "invite_decline_words"])), Some(Answer::Decline));
        assert_eq!(Answer::of(&path(&["call_invite", "invite_frame"])), None);
    }
}
