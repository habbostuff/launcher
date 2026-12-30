use render::{Quad, TexRect};
use ui::layout::TOOL_TIP_CAPTION;
use ui::window::Window;

use super::user_view::AVATAR_SLOT;
use crate::additions::{PORTRAIT, TURN_ICON};
use crate::host::State;

pub const FRAME: &str = "avatar_image_profile_link";
const TIP: &str = "Trocar entre o boneco e o retrato";
const FULL_HEIGHT: i32 = 126;
const TURN_SIZE: i32 = 18;
const TURN_MARGIN: i32 = 4;

pub struct Hung {
    pub frame: (i32, i32),
    portrait: Option<TexRect>,
    turn: TexRect,
}

pub fn is_hung(state: &State, index: i32) -> bool {
    state.units.get(index).is_some_and(|unit| state.additions.portrait.is_of(&unit.info.name))
}

pub fn hung(state: &State, window: &Window, index: i32) -> Option<Hung> {
    if !is_hung(state, index) {
        return None;
    }
    let portrait = state.assets.peek_image(PORTRAIT)?;
    let turn = state.assets.peek_image(TURN_ICON)?;
    let frame = window.root.find(FRAME)?;
    frame.find(AVATAR_SLOT).filter(|slot| slot.visible)?;
    Some(Hung { frame: (frame.rect.w, frame.rect.h), portrait: Some(portrait).filter(|_| !state.additions.portrait.is_turned()), turn })
}

fn cut(portrait: TexRect, height: i32) -> TexRect {
    let shown = i32::from(portrait.h) * height.min(FULL_HEIGHT) / FULL_HEIGHT;
    TexRect { h: u16::try_from(shown).unwrap_or(portrait.h), ..portrait }
}

impl Hung {
    pub fn dress(&self, avatar: (i32, i32), quads: &mut Vec<Quad>) {
        let (width, height) = self.frame;
        match self.portrait {
            Some(portrait) => {
                quads.clear();
                quads.push(Quad::sprite(cut(portrait, height), 0.0, 0.0, false).scaled(width as f32, height as f32));
            }
            None => {
                let (dx, dy) = ((width - avatar.0) / 2, (height - avatar.1) / 2);
                quads.iter_mut().for_each(|quad| *quad = quad.translated(dx as f32, dy as f32));
            }
        }
        let (x, y) = (width - TURN_SIZE - TURN_MARGIN, height - TURN_SIZE - TURN_MARGIN);
        quads.push(Quad::sprite(self.turn, x as f32, y as f32, false).scaled(TURN_SIZE as f32, TURN_SIZE as f32));
    }
}

pub fn explain(window: &mut Window) {
    if let Some(frame) = window.node_mut(FRAME) {
        frame.vars.insert(TOOL_TIP_CAPTION.into(), TIP.into());
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const PICTURE: TexRect = TexRect { x: 0, y: 0, w: 156, h: 252, page: 0 };
    const TURN: TexRect = TexRect { x: 0, y: 0, w: 9, h: 9, page: 0 };

    #[test]
    fn the_portrait_takes_the_place_of_the_avatar() {
        let mut quads = vec![Quad::sprite(TURN, 0.0, 0.0, false); 3];
        Hung { frame: (78, 126), portrait: Some(PICTURE), turn: TURN }.dress((40, 100), &mut quads);
        assert_eq!((quads.len(), quads[0].axis_x, quads[0].axis_y), (2, [78.0, 0.0], [0.0, 126.0]));
        assert_eq!(quads[1].origin, [56.0, 104.0]);
    }

    #[test]
    fn a_turned_portrait_leaves_the_avatar_where_it_was() {
        let mut quads = vec![Quad::sprite(TURN, 1.0, 2.0, false)];
        Hung { frame: (78, 126), portrait: None, turn: TURN }.dress((38, 106), &mut quads);
        assert_eq!((quads.len(), quads[0].origin), (2, [21.0, 12.0]));
    }

    #[test]
    fn a_shorter_frame_cuts_the_portrait_and_does_not_squash_it() {
        assert_eq!((cut(PICTURE, 126).h, cut(PICTURE, 106).h), (252, 212));
    }
}
