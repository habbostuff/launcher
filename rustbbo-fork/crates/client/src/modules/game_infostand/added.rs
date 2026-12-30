use ui::layout::Node;
use ui::param::PARENT_CONTEXT;
use ui::skin::Rect;
use ui::window::Window;

use crate::additions::{Stand, StandRoom};

const LIST: &str = "infostand_element_list";
const ROOM: &str = "added_room";
const SPACER: &str = "added_spacer";
const SPACER_COLOR: u32 = 0x33_3333;

fn is_spacer(node: &Node) -> bool {
    node.background && node.rect.h == 1
}

pub fn add_to(window: &mut Window) {
    let Some(list) = window.node_mut(LIST) else { return };
    let color = list.children.iter().find(|node| is_spacer(node)).and_then(|spacer| spacer.color).unwrap_or(SPACER_COLOR);
    let line = Rect::new(0, 0, list.rect.w, 1);
    let room = Node { name: ROOM.into(), rect: line, params: PARENT_CONTEXT, visible: false, ..Node::default() };
    let spacer = Node { name: SPACER.into(), background: true, color: Some(color), ..room.clone() };
    list.children.extend([spacer, room]);
}

pub fn follow(window: &mut Window, stand: &StandRoom, fit: impl FnOnce(&mut Window)) {
    let Some(room) = window.root.find(ROOM) else { return };
    let (shown, height) = (if room.visible { room.rect.h } else { 0 }, stand.asked);
    if shown == height {
        return;
    }
    if let Some(room) = window.node_mut(ROOM) {
        (room.visible, room.rect.h) = (height > 0, height);
    }
    window.show(SPACER, height > 0);
    fit(window);
}

pub fn give(window: &Window, stand: &mut StandRoom) {
    let is_shown = window.root.find(ROOM).is_some_and(|room| room.visible);
    let room = window.rect_of(ROOM).filter(|_| is_shown);
    stand.given = Some(Stand { window: window.id(), room });
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_room_appears_and_goes_with_what_is_put_in_it() {
        let spacer = Node { rect: Rect::new(0, 0, 170, 1), background: true, color: Some(7), ..Node::default() };
        let list = Node {
            kind: "itemlist_vertical".into(),
            name: LIST.into(),
            rect: Rect::new(10, 10, 170, 1),
            children: vec![spacer],
            ..Node::default()
        };
        let mut window = Window::new(Node { rect: Rect::new(0, 0, 190, 40), children: vec![list], ..Node::default() });
        add_to(&mut window);
        assert_eq!(window.root.find(SPACER).and_then(|spacer| spacer.color), Some(7), "the one of its stand");
        let mut room = |asked: i32| {
            let mut stand = StandRoom { asked, given: None };
            follow(&mut window, &stand, |window| window.arrange());
            give(&window, &mut stand);
            stand.given.and_then(|given| given.room).map(|room| (room.w, room.h))
        };
        assert_eq!((room(0), room(60), room(0)), (None, Some((170, 60)), None));
    }
}
