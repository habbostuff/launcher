mod status;

use framework::{Manifest, Module, ModuleDef};

pub(super) use self::status::Draft;
use self::status::{PasteGuard, Status, TypingStatus};
use super::outgoing::{draft, revise_whisper};
use crate::host::{Client, Ctx, Event};

#[derive(Default)]
pub struct ChatTyping {
    status: TypingStatus,
    paste: PasteGuard,
    last: String,
    resync: bool,
}

impl ModuleDef<Client> for ChatTyping {
    const MANIFEST: Manifest =
        Manifest::new("game_chat_typing").describe("Typing status sent while writing in the room chat input").autoload(48);
}

impl ChatTyping {
    fn send(ctx: &mut Ctx, status: Option<Status>) {
        let state = &*ctx.state;
        if state.room.is_none() || state.snow_war.is_in_arena() || state.chat_block.blocked() || state.habits.hides_typing() {
            return;
        }
        match status {
            Some(Status::Typing) => ctx.send("StartTyping", |_| {}),
            Some(Status::Stopped) => ctx.send("CancelTyping", |_| {}),
            None => {}
        }
    }
}

impl Module<Client> for ChatTyping {
    fn event(&mut self, ctx: &mut Ctx, event: &Event) {
        match event {
            Event::RoomEntered { .. } | Event::RoomLeft => {
                self.status.release();
                self.resync = true;
                ctx.state.input.clear();
                ctx.state.input_selection = Default::default();
            }
            Event::Text { line, .. } if !line.is_empty() => {
                let out = self.status.silence();
                Self::send(ctx, out);
                self.resync = true;
            }
            _ => {}
        }
    }

    fn update(&mut self, ctx: &mut Ctx, _dt: f32) {
        let now = ctx.time() * 1000.0;
        if !ctx.state.shows_chat_input() {
            let out = self.status.silence();
            Self::send(ctx, out);
            return;
        }
        if std::mem::take(&mut self.resync) {
            self.last.clone_from(&ctx.state.input);
        } else if ctx.state.input != self.last {
            if !ctx.state.input.is_empty() && !self.paste.accepts(self.last.chars().count(), ctx.state.input.chars().count(), now) {
                ctx.state.input.clear();
                ctx.state.input_selection = Default::default();
            }
            revise_whisper(ctx, &self.last);
            self.last.clone_from(&ctx.state.input);
            let out = self.status.input_changed(draft(ctx, &self.last), now);
            Self::send(ctx, out);
        }
        let out = self.status.tick(now);
        Self::send(ctx, out);
    }
}

#[cfg(test)]
mod tests {
    use room::heightmap::FloorMap;

    use super::*;
    use crate::engine::Engine;
    use crate::modules::game_room::RoomView;

    fn told_while_writing(hides_typing: bool) -> Vec<&'static str> {
        let mut engine = Engine::new(Default::default(), |modules| {
            modules.register::<ChatTyping>();
        });
        engine.modules.load(&mut engine.state, "game_chat_typing").expect("the module");
        engine.state.room = Some(RoomView::arena(9, FloorMap::parse("00\r00\r", false, -1)));
        if hides_typing {
            engine.state.habits.switch_typing(None);
        }
        engine.modules.update(&mut engine.state, 0.1);
        engine.state.input = "oi".into();
        let mut told = Vec::new();
        for _ in 0..3 {
            engine.modules.update(&mut engine.state, 1.1);
            engine.modules.bus.outbox.drain(|name, _| told.push(name));
        }
        told
    }

    #[test]
    fn the_room_is_told_unless_the_player_hides_it() {
        assert_eq!(told_while_writing(false), ["StartTyping"]);
        assert!(told_while_writing(true).is_empty());
    }
}
