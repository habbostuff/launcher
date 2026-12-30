use crate::color::Color;
use crate::objects::Tile;
use crate::room::{Direction, Furni, FurniClass, FurniId, FurniLook, FurniShape, Photo};

/// The furni of the room.
#[plugin_macros::calls(Furniture)]
pub trait FurnitureHost {
    /// Every furni of the room, on the floor and on the walls.
    fn all(&mut self) -> Vec<Furni>;

    /// The furni of the room with this name or this code, in capitals or not.
    fn named(&mut self, name: &str) -> Vec<Furni>;

    /// The furni of the floor at this distance of a tile or less. With 0, the ones on the tile.
    fn near(&mut self, tile: Tile, distance: i32) -> Vec<Furni>;

    /// The one that is selected.
    fn selected(&mut self) -> Option<Furni>;

    /// The one under the pointer.
    fn under_pointer(&mut self) -> Option<Furni>;

    /// One of them by its id.
    fn with_id(&mut self, id: FurniId) -> Option<Furni>;

    /// The ones with this code. `class.in_room()` does the same.
    fn of_class(&mut self, code: &str) -> Vec<Furni>;

    /// A kind of furni of the hotel by its name or its code. `FurniClass::named("…")` does the same.
    fn class_named(&mut self, name: &str) -> Option<FurniClass>;

    /// The kinds of furni whose name has these words, 100 at most. `FurniClass::search("…")` does the same.
    fn search_classes(&mut self, words: &str) -> Vec<FurniClass>;

    /// The photo that one of the wall shows. `furni.photo()` does the same.
    fn photo(&mut self, id: FurniId) -> Option<Photo>;

    /// Uses one, like a double click. `furni.use_it()` does the same.
    #[needs(Furni)]
    fn use_it(&mut self, id: FurniId);

    /// Clicks one. `furni.click()` does the same.
    #[needs(Click)]
    fn click(&mut self, id: FurniId);

    /// Moves one to a tile. `furni.move_to(tile)` does the same.
    #[needs(Furni)]
    fn move_to(&mut self, id: FurniId, tile: Tile, direction: Direction);

    /// Turns one to its next direction. `furni.turn()` does the same.
    #[needs(Furni)]
    fn turn(&mut self, id: FurniId);

    /// Picks one up. `furni.pick_up()` does the same.
    #[needs(Furni)]
    fn pick_up(&mut self, id: FurniId);

    /// How high a kind of furni is and where it can look, by its code. `class.shape()` does the same.
    fn shape(&mut self, code: &str) -> Option<FurniShape>;

    /// Shows at this height the furni that goes with the pointer, to place it or to move it. `None` shows it on what there is again.
    /// It only changes how it is seen: the hotel still leaves it on what there is.
    fn carry_at(&mut self, height: Option<f32>);

    /// The colours that one can be painted with. It is empty when it cannot change its colour. `furni.palette()` does the same.
    fn palette(&mut self, id: FurniId) -> Vec<Color>;

    /// The colour that one is painted with. `furni.color()` does the same.
    fn color(&mut self, id: FurniId) -> Option<Color>;

    /// Paints one with a colour of its palette, when you have rights. `furni.recolor(color)` does the same.
    #[needs(Furni)]
    fn recolor(&mut self, id: FurniId, color: Color);

    /// The states a kind of furni has pictures for, by its code. `class.states()` does the same.
    fn states(&mut self, code: &str) -> Vec<i32>;

    /// Turns and paints the furni that goes with the pointer, and the next ones like it: ask for it after `Inventory.place_many(…)` or
    /// another that takes one. It is placed so. The state only changes how it is seen until then: the hotel gives it its own.
    #[needs(UseInventory)]
    fn carry_like(&mut self, look: FurniLook);
}
