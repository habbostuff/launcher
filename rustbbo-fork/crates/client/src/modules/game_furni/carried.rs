use super::recolor;
use crate::host::State;
use crate::scene::placement::insert_class;
use crate::session::builders_club;

const LOOKS_BEFORE_IT_COMES: u8 = 30;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Whose {
    Next { looks_left: u8 },
    Kind { type_id: i32, item: Option<i32> },
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct CarriedLike {
    direction: Option<i32>,
    state: Option<i32>,
    color: Option<u32>,
    whose: Whose,
}

impl CarriedLike {
    pub fn asked(direction: Option<i32>, state: Option<i32>, color: Option<u32>) -> Self {
        Self { direction, state, color, whose: Whose::Next { looks_left: LOOKS_BEFORE_IT_COMES } }
    }
}

pub fn follow(like: &mut Option<CarriedLike>, carried: Option<(i32, bool)>) {
    let Some(known) = like else {
        *like = carried
            .filter(|(_, wall)| !wall)
            .map(|(type_id, _)| CarriedLike { whose: Whose::Kind { type_id, item: None }, ..CarriedLike::asked(None, None, None) });
        return;
    };
    let whose = match (known.whose, carried) {
        (Whose::Next { .. }, Some((type_id, false))) => Some(Whose::Kind { type_id, item: None }),
        (Whose::Next { looks_left }, None) => looks_left.checked_sub(1).map(|looks_left| Whose::Next { looks_left }),
        (whose @ Whose::Kind { type_id, .. }, Some((now, false))) if type_id == now => Some(whose),
        _ => None,
    };
    match whose {
        Some(whose) => known.whose = whose,
        None => *like = None,
    }
}

pub fn turned(like: &mut Option<CarriedLike>, carried: i32, direction: i32) {
    if let Some(like) = like
        && let Whose::Kind { item, .. } = &mut like.whose
    {
        (*item, like.direction) = (Some(carried), Some(direction));
    }
}

pub fn dress(state: &mut State, carried: i32) {
    let Some(like) = &mut state.furni.carried_like else { return };
    let Whose::Kind { item, .. } = &mut like.whose else { return };
    if item.replace(carried) == Some(carried) {
        return;
    }
    let CarriedLike { direction, state: shown, color, .. } = *like;
    if let (Some(direction), Some(placing)) = (direction, &mut state.furni.placing) {
        placing.turn_to(direction);
    }
    if let Some(color) = color
        && insert_class(state).is_some_and(|class| recolor::takes(state, class, color))
    {
        builders_club::paint(state, color);
    }
    if let Some(shown) = shown {
        state.placing_look.state = shown;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const CHAIR: Option<(i32, bool)> = Some((7, false));

    #[test]
    fn what_is_asked_waits_for_the_furni_and_stays_for_the_ones_like_it() {
        let mut like = Some(CarriedLike::asked(Some(90), Some(2), None));
        follow(&mut like, None);
        follow(&mut like, CHAIR);
        turned(&mut like, 31, 180);
        follow(&mut like, CHAIR);
        assert_eq!(like.map(|like| (like.direction, like.state)), Some((Some(180), Some(2))));
        follow(&mut like, Some((8, false)));
        assert_eq!(like, None, "another kind of furni comes as it is");
    }

    #[test]
    fn it_is_forgotten_when_nothing_is_carried_or_nothing_comes() {
        let mut like = Some(CarriedLike::asked(Some(90), None, None));
        follow(&mut like, CHAIR);
        follow(&mut like, None);
        assert_eq!(like, None);
        let mut waiting = Some(CarriedLike::asked(Some(90), None, None));
        (0..=LOOKS_BEFORE_IT_COMES).for_each(|_| follow(&mut waiting, None));
        assert_eq!(waiting, None);
        let mut hung = Some(CarriedLike::asked(Some(90), None, None));
        follow(&mut hung, Some((7, true)));
        assert_eq!(hung, None);
    }

    #[test]
    fn a_furni_turned_by_hand_keeps_its_side_for_the_next_one() {
        let mut like = None;
        follow(&mut like, CHAIR);
        turned(&mut like, 31, 90);
        follow(&mut like, CHAIR);
        assert_eq!(like.and_then(|like| like.direction), Some(90));
    }
}
