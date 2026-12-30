//! HabboStuff: hides a person from this screen, in every room, until the player shows them again. The hotel is never told.

mod views;
mod window;

use framework::{Manifest, Module, ModuleDef};
use proto::messages::UnitKind;

use self::window::{Click, HiddenWindow};
use crate::additions::{AdditionUse, MenuOwner};
use crate::engine::pick::Target;
use crate::host::{Client, Ctx, Event, Frame, State};
use crate::modules::game_avatar::own_unit;

const HIDE: &str = "Esconder";
const SHOW: &str = "Mostrar de novo";
const LIST: &str = "Escondidos";

#[derive(Default)]
pub struct Hiding {
    window: Option<HiddenWindow>,
}

impl ModuleDef<Client> for Hiding {
    const MANIFEST: Manifest = Manifest::new("client_hidden")
        .views(views::VIEWS)
        .describe("Hides the people the player does not want to see, on this screen only")
        .autoload(18)
        .layer(121);
}

/// What the menu of this one offers: the list in the menu of the player, hiding in the menus of the others.
fn label(state: &State, index: i32) -> Option<String> {
    let unit = state.units.get(index).filter(|unit| unit.info.kind == UnitKind::User && !unit.blocked)?;
    if own_unit(state) == Some(index) {
        let count = state.hidden.people().len();
        return (count > 0).then(|| format!("{LIST} ({count})"));
    }
    // Whom the team took out does not come back from here.
    let is_offered = !state.hidden.is_taken_out(&unit.info.name);
    is_offered.then(|| if unit.is_hidden { SHOW } else { HIDE }.to_owned())
}

fn deselect(ctx: &mut Ctx) {
    ctx.state.selected = None;
    ctx.emit(Event::Selected(None));
}

fn hide(ctx: &mut Ctx, id: i32, name: &str) {
    let state = &mut *ctx.state;
    state.hidden.hide(id, name, state.settings.cache_dir.as_deref());
    state.units.mark_hidden(&state.hidden, state.me.as_ref().map(|me| me.id));
    deselect(ctx);
}

fn show(ctx: &mut Ctx, id: i32) {
    let state = &mut *ctx.state;
    state.hidden.show(id, state.settings.cache_dir.as_deref());
    state.units.mark_hidden(&state.hidden, state.me.as_ref().map(|me| me.id));
}

impl Hiding {
    fn offer(ctx: &mut Ctx, index: i32) {
        let owner = MenuOwner::Unit(index);
        let label = label(ctx.state, index).map(|label| (owner, label));
        ctx.state.additions.menu.set_hide(label);
        ctx.emit(Event::Addition(AdditionUse::MenuChanged(owner)));
    }

    fn choose(&mut self, ctx: &mut Ctx, index: i32) {
        if own_unit(ctx.state) == Some(index) {
            self.window = if self.window.is_some() { None } else { HiddenWindow::open(ctx) };
            return;
        }
        let Some((id, name, is_hidden)) = ctx.state.units.get(index).map(|unit| (unit.info.web_id, unit.info.name.clone(), unit.is_hidden))
        else {
            return;
        };
        if is_hidden {
            return show(ctx, id);
        }
        hide(ctx, id, &name);
        if self.window.is_none() {
            self.window = HiddenWindow::open(ctx);
        }
    }
}

impl Module<Client> for Hiding {
    fn event(&mut self, ctx: &mut Ctx, event: &Event) {
        match *event {
            Event::Selected(Some(Target::Unit(index))) => Self::offer(ctx, index),
            Event::Addition(AdditionUse::MenuHide(index)) => self.choose(ctx, index),
            _ => match self.window.as_mut().and_then(|window| window.event(ctx.state, event)) {
                Some(Click::Close) => self.window = None,
                Some(Click::Show(id)) => show(ctx, id),
                None => {}
            },
        }
    }

    fn draw(&mut self, ctx: &mut Ctx, frame: &mut Frame) {
        if let Some(window) = &mut self.window {
            window.draw(ctx, frame);
        }
    }
}
