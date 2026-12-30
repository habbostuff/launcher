use crate::desktop::WindowId;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Room {
    pub host: WindowId,
    pub height: i32,
    is_made: bool,
}

impl Room {
    pub fn new(host: WindowId, height: i32) -> Self {
        Self { host, height, is_made: false }
    }
}

#[derive(Debug, Clone, Default)]
pub struct Guests {
    pub floor: i32,
    rooms: Vec<Room>,
    seated: Vec<(WindowId, WindowId)>,
}

impl Guests {
    pub fn ask(&mut self, rooms: impl IntoIterator<Item = Room>) {
        let before = std::mem::take(&mut self.rooms);
        let was_made = |room: &Room| before.iter().any(|old| old.is_made && (old.host, old.height) == (room.host, room.height));
        self.rooms = rooms.into_iter().map(|room| Room { is_made: was_made(&room), ..room }).collect();
    }

    pub fn make(&mut self, host: WindowId) -> i32 {
        let Some(room) = self.rooms.iter_mut().find(|room| room.host == host) else { return 0 };
        room.is_made = true;
        room.height
    }

    pub fn height_of(&self, host: WindowId) -> i32 {
        self.rooms.iter().find(|room| room.host == host && room.is_made).map_or(0, |room| room.height)
    }

    pub fn is_made(&self, host: WindowId) -> bool {
        self.rooms.iter().any(|room| room.host == host && room.is_made)
    }

    pub fn seat(&mut self, seated: impl IntoIterator<Item = (WindowId, WindowId)>) {
        self.seated.clear();
        self.seated.extend(seated);
    }

    pub fn host_of(&self, guest: WindowId) -> Option<WindowId> {
        self.seated.iter().find(|(seated, _)| *seated == guest).map(|(_, host)| *host)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_room_is_made_when_its_window_is_painted_with_it() {
        let (mut guests, host) = (Guests::default(), WindowId::next());
        guests.ask([Room::new(host, 40)]);
        assert!(!guests.is_made(host));
        assert_eq!((guests.make(host), guests.make(WindowId::next())), (40, 0));
        guests.ask([Room::new(host, 40)]);
        assert!(guests.is_made(host));
        guests.ask([Room::new(host, 52)]);
        assert!(!guests.is_made(host), "it has another height now");
    }
}
