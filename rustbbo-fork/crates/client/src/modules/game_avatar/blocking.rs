use proto::messages::{RoomUnit, UnitKind, WornCollectibles};

use super::{Unit, Units};
use crate::session::hidden::HiddenPeople;
use crate::session::social::Social;

const NO_RANK: i32 = -1;
const NO_GROUP: i32 = -1;
const MALE: &str = "M";

fn blanked(info: &RoomUnit) -> RoomUnit {
    RoomUnit {
        name: String::new(),
        motto: String::new(),
        figure: String::new(),
        sex: MALE.into(),
        group_id: NO_GROUP,
        group_name: String::new(),
        achievement_score: 0,
        badges_rank: NO_RANK,
        collectibles: WornCollectibles::default(),
        ..info.clone()
    }
}

impl Unit {
    pub fn info_mut(&mut self) -> &mut RoomUnit {
        self.concealed.as_deref_mut().unwrap_or(&mut self.info)
    }

    fn set_blocked(&mut self, blocked: bool) {
        self.blocked = blocked;
        self.look.forget();
    }

    fn conceal(&mut self) {
        if self.concealed.is_none() {
            let blank = blanked(&self.info);
            self.concealed = Some(Box::new(std::mem::replace(&mut self.info, blank)));
        }
        self.set_blocked(true);
    }

    fn reveal(&mut self) {
        if let Some(info) = self.concealed.take() {
            self.info = *info;
        }
        self.set_blocked(false);
    }
}

impl Units {
    pub fn mark_blocked(&mut self, social: &Social) {
        for unit in self.map.values_mut().filter(|unit| unit.info.kind == UnitKind::User && !unit.blocked) {
            if social.is_blocked(unit.info.web_id) {
                unit.conceal();
            }
        }
    }

    /// The player is never hidden from themselves, even with an account that was hidden while playing with another one.
    pub fn mark_hidden(&mut self, hidden: &HiddenPeople, me: Option<i32>) {
        for unit in self.map.values_mut().filter(|unit| unit.info.kind == UnitKind::User) {
            let is_unwanted = hidden.hides(unit.info.web_id) || hidden.is_taken_out(&unit.info.name);
            unit.is_hidden = is_unwanted && me != Some(unit.info.web_id);
            if unit.is_hidden {
                unit.bounds = None;
            }
        }
    }

    /// Where somebody hidden stands: those tiles are taken, although nobody is seen there.
    pub fn hidden_tiles(&self) -> impl Iterator<Item = (i32, i32)> {
        self.map.values().filter(|unit| unit.is_hidden && !unit.motion.is_moving()).map(|unit| {
            let at = unit.motion.position();
            (at.x.round() as i32, at.y.round() as i32)
        })
    }

    pub fn block(&mut self, user_id: i32) {
        self.user_mut(user_id).into_iter().for_each(Unit::conceal);
    }

    pub fn unblock(&mut self, user_id: i32) {
        self.user_mut(user_id).into_iter().for_each(Unit::reveal);
    }

    fn user_mut(&mut self, user_id: i32) -> Option<&mut Unit> {
        self.map.values_mut().find(|unit| unit.info.kind == UnitKind::User && unit.info.web_id == user_id)
    }
}
