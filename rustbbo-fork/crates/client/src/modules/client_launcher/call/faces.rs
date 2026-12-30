use avatar::compose::Composer;
use avatar::figure::{FigureEntry, parse_figure};
use proto::messages::UnitKind;
use render::Quad;

use super::room::Person;
use crate::host::State;
use crate::imaging::portrait::{Crop, Faces};

/// The look somebody has now: the one seen in the room before the one the launcher knows.
pub fn figure_of(state: &State, person: &Person) -> Vec<FigureEntry> {
    let here = state.units.map.values().find(|unit| unit.info.kind == UnitKind::User && unit.info.name == person.nick);
    match (here, &person.figure) {
        (Some(unit), _) => unit.figure.clone(),
        (None, Some(figure)) => parse_figure(figure),
        (None, None) => Vec::new(),
    }
}

#[derive(Default)]
pub struct Portraits {
    composer: Composer,
}

impl Portraits {
    pub fn face(&mut self, state: &mut State, figure: &[FigureEntry], area: impl FnOnce(Crop) -> Crop) -> Option<Quad> {
        if figure.is_empty() {
            return None;
        }
        let boot = state.boot.as_ref()?;
        let mut faces = Faces { avatar: &boot.content.avatar, gamedata: &boot.gamedata, assets: &mut state.assets };
        let image = faces.user_face(&mut self.composer, &mut state.compositions, figure, area)?;
        Some(Quad::sprite(image, 0.0, 0.0, false))
    }
}
