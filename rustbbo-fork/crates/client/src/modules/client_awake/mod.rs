//! HabboStuff: with `:afk` the hotel does not take the player for absent, in any room, until they write it again.

use framework::{Manifest, Module, ModuleDef};

use crate::host::{Client, Ctx, State};
use crate::modules::game_avatar::{POSTURE_SIT, own_unit};
use crate::modules::game_walk;

const PERIOD: f64 = 60.0;
const NO_EXPRESSION: i32 = 0;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Sign {
    Expression,
    /// An expression would end the dance. This tile is out of the room, so nobody moves.
    Step(i32, i32),
}

#[derive(Default)]
pub struct Awake {
    due: Option<f64>,
}

impl ModuleDef<Client> for Awake {
    const MANIFEST: Manifest =
        Manifest::new("client_awake").describe("Keeps the player awake in every room while they ask for it with :afk").autoload(50);
}

fn sign(state: &State) -> Option<Sign> {
    let me = state.units.get(own_unit(state)?)?;
    if me.dance.is_none() || me.posture.as_deref() == Some(POSTURE_SIT) {
        return Some(Sign::Expression);
    }
    let (width, height) = state.room.as_ref()?.size();
    Some(Sign::Step(width, height))
}

impl Module<Client> for Awake {
    fn update(&mut self, ctx: &mut Ctx, _dt: f32) {
        if !ctx.state.habits.stays_awake() || ctx.state.room.is_none() {
            self.due = None;
            return;
        }
        let now = ctx.time();
        if now < *self.due.get_or_insert(now + PERIOD) {
            return;
        }
        self.due = Some(now + PERIOD);
        match sign(ctx.state) {
            Some(Sign::Expression) => ctx.send("AvatarExpression", |w| {
                w.int(NO_EXPRESSION);
            }),
            Some(Sign::Step(x, y)) => ctx.send(game_walk::MESSAGE, |w| {
                w.int(x).int(y);
            }),
            None => {}
        }
    }
}

#[cfg(test)]
mod tests;
