use ui::layout::Node;
use ui::window::Window;

use super::AvatarMenu;
use crate::engine::Engine;
use crate::engine::pick::Target;
use crate::host::{Ctx, Event, Settings};
use framework::Module;

#[test]
fn the_menu_of_a_user_closes_when_the_room_is_left() {
    for event in [Event::RoomLeft, Event::RoomEntered { room_id: 4 }] {
        let mut engine = Engine::new(Settings::default(), |_| {});
        engine.state.selected = Some(Target::Unit(7));
        let mut menu = AvatarMenu { window: Some(Window::new(Node::default())), unit: Some(7), hovered: Some(7), ..AvatarMenu::default() };
        menu.event(&mut Ctx { state: &mut engine.state, bus: &mut engine.modules.bus, module: "game_avatar_menu" }, &event);
        assert!(menu.window.is_none() && menu.unit.is_none() && menu.hovered.is_none());
        assert_eq!(engine.state.selected, None);
    }
}
