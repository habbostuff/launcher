use plugins::api::{FloorEditorHost, FloorPlan};
use plugins::events::{FloorChange, FloorPlanChange};
use plugins::objects::Tile;
use plugins::room::Direction;

use super::Desk;
use crate::host::Event;
use crate::modules::game_floor_plan::draft::{Draft, Drawing, Origin};

fn plan_of(drawing: &Drawing) -> FloorPlan {
    FloorPlan {
        rows: drawing.rows.clone(),
        door: drawing.entry.map(|(x, y)| Tile { x, y }),
        door_direction: Direction::of_degrees(drawing.entry_dir * 45),
    }
}

fn drawing_of(plan: &FloorPlan) -> Drawing {
    Drawing {
        rows: plan.rows.clone(),
        entry: plan.door.map(|tile| (tile.x, tile.y)),
        entry_dir: Direction::ALL.iter().position(|&direction| direction == plan.door_direction).unwrap_or(0) as i32,
    }
}

pub fn floor_change_of(draft: &Draft) -> FloorPlanChange {
    let why = match draft.origin {
        Origin::Room => FloorChange::Loaded,
        Origin::Player => FloorChange::Drawn,
        Origin::Plugin => FloorChange::ByPlugin,
    };
    FloorPlanChange { plan: plan_of(&draft.drawing), why }
}

impl FloorEditorHost for Desk<'_, '_> {
    fn plan(&mut self) -> Option<FloorPlan> {
        self.ctx.state.floor_draft.as_ref().map(|draft| plan_of(&draft.drawing))
    }

    fn set_plan(&mut self, plan: &FloorPlan) {
        if self.ctx.state.floor_draft.is_some() {
            self.ctx.emit(Event::DrawFloor(Box::new(drawing_of(plan))));
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_plan_is_the_same_after_going_to_the_plugin_and_back() {
        let drawing = Drawing { rows: vec![vec![None, Some(0)], vec![Some(32), None]], entry: Some((1, 0)), entry_dir: 6 };
        assert_eq!(drawing_of(&plan_of(&drawing)), drawing);
    }
}
