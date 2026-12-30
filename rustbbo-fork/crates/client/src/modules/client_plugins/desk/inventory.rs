use assets::gamedata::FurniType;
use plugins::api::InventoryHost;
use plugins::belongings::{Belongings, Carried, OwnedBadge, OwnedBot, OwnedFurni, OwnedKind, OwnedPet};
use plugins::color::Color;
use plugins::objects::Tile;
use plugins::room::FurniClass;
use proto::messages::{MAX_WORN_BADGES, write_activated_badges};

use super::Desk;
use super::things::{class_with_type, kind_named, kinds_with};
use crate::host::{Ctx, Event, Placement, State};
use crate::imaging::recolor_palette::colour_of;
use crate::modules::client_plugins::records::inventory::Inventory;
use crate::modules::game_furni::widget::OwnedItem;
use crate::scene::placement::insert_class;
use crate::session::builders_club::{Sample, room_facts, take_one, take_series};

const NORTH: i32 = 0;

impl Desk<'_, '_> {
    fn owned<T: Default>(&mut self, part: Belongings, read: impl FnOnce(&Inventory, &State) -> T) -> T {
        let now = self.ctx.time();
        let mut records = self.kept.records.borrow_mut();
        let Some(inventory) = records.inventory.as_mut() else { return T::default() };
        if inventory.wants(part, now) {
            ask_for(self.ctx, part);
        }
        read(inventory, self.ctx.state)
    }
}

pub fn carried_by(state: &State) -> Option<Carried> {
    let class = |type_id, wall| Some(class_with_type(state, type_id, wall, insert_class(state)?));
    match state.placing? {
        Placement::Inventory { type_id, wall, .. } => class(type_id, wall).map(Carried::Furni),
        Placement::Builder { type_id, wall, .. } => {
            let color = state.placing_look.values.as_ref().and_then(colour_of).map(Color::of);
            class(type_id, wall).map(|class| Carried::Lent { class, color })
        }
        Placement::Pet(id) => Some(Carried::Pet(id)),
        Placement::Bot(id) => Some(Carried::Bot(id)),
        _ => None,
    }
}

fn is_of_the_club(kind: &FurniType) -> bool {
    kind.builders_club && kind.bc_offer_id >= 0
}

fn lent(state: &State, name: &str) -> Option<(i32, (i32, bool))> {
    let gamedata = &state.boot.as_ref()?.gamedata;
    let (kind, on_wall) = kind_named(gamedata, name, is_of_the_club)?;
    Some((kind.bc_offer_id, (kind.id, on_wall)))
}

fn ask_for(ctx: &mut Ctx, part: Belongings) {
    match part {
        Belongings::Furni if ctx.state.room.is_none() => ctx.send("RequestFurniInventoryWhenNotInRoom", |_| {}),
        Belongings::Furni => ctx.send("RequestFurniInventory", |_| {}),
        Belongings::Badges => {
            ctx.send("GetBadges", |_| {});
            if let Some(id) = ctx.state.me.as_ref().map(|me| me.id) {
                ctx.send("GetSelectedBadges", |w| {
                    w.int(id);
                });
            }
        }
        Belongings::Bots => ctx.send("GetBotInventory", |_| {}),
        Belongings::Pets => ctx.send("GetPetInventory", |_| {}),
        _ => {}
    }
}

impl InventoryHost for Desk<'_, '_> {
    fn is_loaded(&mut self, part: Belongings) -> bool {
        self.owned(part, |inventory, _| inventory.is_loaded(part))
    }

    fn furni(&mut self) -> Vec<OwnedFurni> {
        self.owned(Belongings::Furni, Inventory::furni)
    }

    fn kinds(&mut self) -> Vec<OwnedKind> {
        self.owned(Belongings::Furni, Inventory::kinds)
    }

    fn find(&mut self, name: &str) -> Option<OwnedFurni> {
        self.owned(Belongings::Furni, |inventory, state| inventory.find(state, name))
    }

    fn count(&mut self, name: &str) -> u32 {
        self.owned(Belongings::Furni, |inventory, state| inventory.count(state, name) as u32)
    }

    fn badges(&mut self) -> Vec<OwnedBadge> {
        self.owned(Belongings::Badges, Inventory::badges)
    }

    fn bots(&mut self) -> Vec<OwnedBot> {
        self.owned(Belongings::Bots, |inventory, _| inventory.bots())
    }

    fn pets(&mut self) -> Vec<OwnedPet> {
        self.owned(Belongings::Pets, Inventory::pets)
    }

    fn place(&mut self, furni: i32) {
        let is_wall = self.owned(Belongings::Furni, |inventory, _| inventory.is_wall(furni));
        if let Some(is_wall) = is_wall {
            self.ctx.emit(Event::PlaceOwnedItem(if is_wall { OwnedItem::Wall(furni) } else { OwnedItem::Floor(-furni) }));
        }
    }

    fn place_at(&mut self, furni: i32, tile: Tile) {
        if self.owned(Belongings::Furni, |inventory, _| inventory.is_wall(furni)) == Some(false) {
            self.ctx.send("PlaceObject", |w| {
                w.str(&format!("{furni} {} {} {NORTH}", tile.x, tile.y));
            });
        }
    }

    fn place_bot(&mut self, bot: i32, tile: Tile) {
        self.ctx.send("PlaceBot", |w| {
            w.int(bot).int(tile.x).int(tile.y);
        });
    }

    fn place_pet(&mut self, pet: i32, tile: Tile) {
        self.ctx.send("PlacePet", |w| {
            w.int(pet).int(tile.x).int(tile.y);
        });
    }

    fn wear_badges(&mut self, codes: &[String]) {
        let codes: Vec<&str> = codes.iter().map(String::as_str).take(MAX_WORN_BADGES).collect();
        self.ctx.send("SetActivatedBadges", |w| write_activated_badges(w, &codes));
    }

    fn carried(&mut self) -> Option<Carried> {
        carried_by(self.ctx.state)
    }

    fn place_many(&mut self, name: &str) {
        let first = self.owned(Belongings::Furni, |inventory, state| inventory.find(state, name));
        if let Some(furni) = first {
            self.ctx.emit(Event::PlaceOwnedSeries(furni.id));
        }
    }

    fn is_lent(&mut self, name: &str) -> bool {
        let state = &*self.ctx.state;
        lent(state, name).is_some() && state.builders_club.can_place(room_facts(state), self.ctx.time())
    }

    fn search_lent(&mut self, words: &str) -> Vec<FurniClass> {
        let boot = self.ctx.state.boot.as_ref();
        boot.map(|boot| kinds_with(&boot.gamedata, words, is_of_the_club)).unwrap_or_default()
    }

    fn place_lent(&mut self, name: &str) {
        if let Some((offer, kind)) = lent(self.ctx.state, name).filter(|_| self.is_lent(name)) {
            take_one(self.ctx.state, offer, kind);
        }
    }

    fn place_many_lent(&mut self, name: &str) {
        if let Some((offer, kind)) = lent(self.ctx.state, name).filter(|_| self.is_lent(name)) {
            take_series(self.ctx.state, offer, kind, Sample::default());
            self.ctx.state.quiet_placing = self.ctx.state.placing;
        }
    }

    fn stop_placing(&mut self) {
        if carried_by(self.ctx.state).is_some() {
            self.ctx.state.placing = None;
            self.ctx.state.builders_club.insert = None;
        }
    }
}
