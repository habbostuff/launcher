#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Asked {
    pub least: i32,
    pub wanted: Option<i32>,
    pub can_grow: bool,
}

pub fn shares(line: &[Asked], width: i32) -> Vec<i32> {
    let mut rooms: Vec<i32> = line.iter().map(|asked| asked.least).collect();
    let mut spare = width - rooms.iter().sum::<i32>();
    loop {
        let lacks = |(asked, room): (&Asked, &i32)| asked.wanted.map_or(0, |wanted| wanted - room).max(0);
        let lacking: Vec<i32> = line.iter().zip(&rooms).map(lacks).collect();
        let count = lacking.iter().filter(|lack| **lack > 0).count() as i32;
        let share = spare.checked_div(count).unwrap_or_default();
        if share <= 0 {
            break;
        }
        for (room, lack) in rooms.iter_mut().zip(lacking) {
            *room += lack.min(share);
            spare -= lack.min(share);
        }
    }
    let fills = line.iter().filter(|asked| asked.wanted.is_none()).count() as i32;
    if let Some(share) = spare.checked_div(fills) {
        line.iter().zip(&mut rooms).filter(|(asked, _)| asked.wanted.is_none()).for_each(|(_, room)| *room += share);
    } else if let Some(last) = line.iter().rposition(|asked| asked.can_grow) {
        rooms[last] += spare;
    }
    rooms
}

pub fn columns(needs: &[i32], width: i32) -> Vec<i32> {
    let mut wide = vec![false; needs.len()];
    let even = |wide: &[bool]| {
        let taken: i32 = needs.iter().zip(wide).filter(|(_, is_wide)| **is_wide).map(|(need, _)| need).sum();
        let count = wide.iter().filter(|is_wide| !**is_wide).count() as i32;
        (width - taken).checked_div(count)
    };
    let equal = even(&wide).unwrap_or_default();
    while let Some(room) = even(&wide) {
        let Some(at) = (0..needs.len()).find(|&at| !wide[at] && needs[at] > room) else {
            return needs.iter().zip(&wide).map(|(&need, &is_wide)| if is_wide { need } else { room }).collect();
        };
        wide[at] = true;
    }
    vec![equal; needs.len()]
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_column_that_needs_more_takes_it_from_the_others() {
        assert_eq!(columns(&[50, 60], 160), [80, 80]);
        assert_eq!(columns(&[50, 90], 160), [70, 90]);
        assert_eq!(columns(&[50, 90, 20], 240), [75, 90, 75]);
        assert_eq!(columns(&[90, 90], 160), [80, 80], "there is not enough for all");
    }

    const LEAST: i32 = 150;

    fn text(wanted: i32) -> Asked {
        Asked { least: wanted.min(LEAST), wanted: Some(wanted), can_grow: true }
    }

    fn button(width: i32) -> Asked {
        Asked { least: width, wanted: Some(width), can_grow: false }
    }

    const FIELD: Asked = Asked { least: LEAST, wanted: None, can_grow: true };

    #[test]
    fn a_short_text_leaves_its_room_to_the_others() {
        assert_eq!(shares(&[text(30), text(80)], 300), [30, 270]);
        assert_eq!(shares(&[text(30), text(400)], 300), [30, 270]);
        assert_eq!(shares(&[text(400), text(400)], 340), [170, 170]);
    }

    #[test]
    fn a_button_keeps_its_width_and_is_on_the_right_of_a_text() {
        assert_eq!(shares(&[text(40), button(60)], 300), [240, 60]);
        assert_eq!(shares(&[button(60), text(30), button(50)], 300), [60, 190, 50]);
        assert_eq!(shares(&[button(60), button(50)], 300), [60, 50]);
    }

    #[test]
    fn a_field_fills_what_the_rest_does_not_need() {
        assert_eq!(shares(&[text(40), FIELD, button(60)], 300), [40, 200, 60]);
        assert_eq!(shares(&[FIELD, FIELD], 400), [200, 200]);
    }
}
