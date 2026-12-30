use ui::skin::Rect;
use ui::window::WindowId;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Stand {
    pub window: WindowId,
    pub room: Option<Rect>,
}

#[derive(Debug, Default)]
pub struct StandRoom {
    pub asked: i32,
    pub given: Option<Stand>,
}

impl StandRoom {
    pub fn ready(&self) -> Option<Rect> {
        self.given?.room.filter(|room| room.h == self.asked)
    }
}

#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ShownProfile {
    pub id: i32,
    pub name: String,
    pub motto: String,
    pub figure: String,
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_room_is_ready_when_it_has_the_height_that_was_asked() {
        let room = Rect::new(5, 6, 170, 40);
        let ready = |asked, room| StandRoom { asked, given: Some(Stand { window: WindowId::next(), room }) }.ready();
        assert_eq!((ready(40, Some(room)), ready(52, Some(room)), ready(0, None)), (Some(room), None, None));
    }
}
