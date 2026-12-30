use serde::{Deserialize, Serialize};

use crate::objects::Tile;
use crate::room::Direction;

const LONGEST_SIDE: usize = 64;

/// The floor that is being drawn in the editor of the floor. Nothing of it is in the room until the player saves it.
#[derive(Debug, Clone, PartialEq, Eq, Default, Serialize, Deserialize)]
pub struct FloorPlan {
    /// The height of each tile, row by row from the back, or nothing where there is no floor.
    pub rows: Vec<Vec<Option<u8>>>,
    /// The tile of the door.
    pub door: Option<Tile>,
    /// Where those who come in look.
    pub door_direction: Direction,
}

impl FloorPlan {
    /// The highest a tile can be.
    pub const HIGHEST: u8 = 32;

    /// How many tiles it measures from left to right.
    pub fn width(&self) -> i32 {
        self.rows.iter().map(Vec::len).max().unwrap_or(0) as i32
    }

    /// How many tiles it measures from back to front.
    pub fn length(&self) -> i32 {
        self.rows.len() as i32
    }

    /// The height of a tile, or nothing where there is no floor.
    pub fn height(&self, tile: impl Into<Tile>) -> Option<u8> {
        let Tile { x, y } = tile.into();
        *self.rows.get(usize::try_from(y).ok()?)?.get(usize::try_from(x).ok()?)?
    }

    /// Changes the height of a tile, or takes the floor away from it with `None`. The plan grows when the tile is out of it, up to
    /// 64 on each side.
    pub fn set_height(&mut self, tile: impl Into<Tile>, height: impl Into<Option<u8>>) {
        let Tile { x, y } = tile.into();
        let (Ok(x), Ok(y)) = (usize::try_from(x), usize::try_from(y)) else { return };
        let height = height.into().map(|height| height.min(Self::HIGHEST));
        let is_outside = self.rows.get(y).is_none_or(|row| row.len() <= x);
        if x >= LONGEST_SIDE || y >= LONGEST_SIDE || (is_outside && height.is_none()) {
            return;
        }
        let width = (self.width() as usize).max(x + 1);
        let length = self.rows.len().max(y + 1);
        self.rows.resize_with(length, Vec::new);
        for row in &mut self.rows {
            row.resize(width, None);
        }
        self.rows[y][x] = height;
    }

    /// The tiles that have floor.
    pub fn tiles(&self) -> impl Iterator<Item = Tile> {
        let rows = (0..).zip(&self.rows);
        rows.flat_map(|(y, row)| (0..).zip(row).filter(|(_, height)| height.is_some()).map(move |(x, _)| Tile { x, y }))
    }
}

/// The editor of the floor of the room. `Page::FloorEditor` opens it.
#[plugin_macros::calls(FloorEditor)]
pub trait FloorEditorHost {
    /// What is drawn in the editor now, or nothing when it is closed.
    fn plan(&mut self) -> Option<FloorPlan>;

    /// Changes what is drawn in the editor. The player still has to save it. The tiles with furni stay as they are, and a plan that
    /// is larger than the hotel accepts is left out.
    fn set_plan(&mut self, plan: &FloorPlan);
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_plan_grows_to_the_tile_that_is_drawn() {
        let mut plan = FloorPlan::default();
        plan.set_height((2, 1), 3);
        assert_eq!((plan.width(), plan.length()), (3, 2));
        assert_eq!((plan.height((2, 1)), plan.height((0, 0)), plan.height((9, 9))), (Some(3), None, None));
        assert_eq!(plan.tiles().collect::<Vec<_>>(), [Tile { x: 2, y: 1 }]);
    }

    #[test]
    fn what_does_not_fit_changes_nothing() {
        let mut plan = FloorPlan::default();
        plan.set_height((1, 1), 40);
        assert_eq!(plan.height((1, 1)), Some(FloorPlan::HIGHEST));
        let before = plan.clone();
        for tile in [(-1, 0), (0, -1), (64, 0), (0, 64)] {
            plan.set_height(tile, 0);
        }
        plan.set_height((9, 9), None);
        assert_eq!(plan, before);
    }
}
