use proto::messages::UnitKind;
use ui::layout::Node;
use ui::window::{Context, Window};

use super::blocked::DisplayName;
use super::anchor::{AVATAR_OFFSET, Anchor};
use crate::widgets::context_menu::fade::context_fade;
use ui::animation::{DelayedFade, Fading};

pub const PET_OFFSET: i32 = 4;
const HEIGHT: i32 = 39;
const FRIEND_COLOR: u32 = 0xFF9D_BF5A;
const FRIEND_FADE_DELAY_MS: f64 = 8000.0;
const BORDER: &str = "border";
const NAME: &str = "name";

pub struct NameTag {
    pub window: Window,
    pub index: i32,
    pub user_id: i32,
    pub clearance: i32,
    pub anchor: Anchor,
    relationship: i32,
    is_marked: bool,
    fade: DelayedFade,
}

pub struct Shown<'a> {
    pub index: i32,
    pub user_id: i32,
    pub name: DisplayName<'a>,
    pub kind: UnitKind,
    pub fading: Fading,
    pub relationship: i32,
}

impl NameTag {
    pub fn new(template: &Node, shown: Shown, now_ms: f64) -> Self {
        let mut window = Window::new(template.clone()).in_context(Context::Widgets);
        shown.name.write(&mut window, NAME);
        window.show("change_name_container", false);
        resize_height(&mut window, HEIGHT);
        super::view::relationship_icon(&mut window, shown.relationship);
        let clearance = if shown.kind == UnitKind::Pet { PET_OFFSET } else { AVATAR_OFFSET };
        let fade = context_fade(now_ms, shown.fading);
        Self {
            window,
            index: shown.index,
            user_id: shown.user_id,
            clearance,
            anchor: Anchor::default(),
            relationship: shown.relationship,
            is_marked: false,
            fade,
        }
    }

    pub fn friend(mut self) -> Self {
        self.window.root.colorize(FRIEND_COLOR);
        self.fade = self.fade.with_delay(FRIEND_FADE_DELAY_MS);
        self
    }

    /// Who plays with the launcher has its mark where a friend has a heart. They may open it while the name is on the screen.
    pub fn mark(&mut self, plays_with_launcher: bool) {
        let is_marked = plays_with_launcher && self.relationship == 0;
        if is_marked != self.is_marked {
            self.is_marked = is_marked;
            if is_marked {
                super::view::launcher_mark(&mut self.window);
            } else {
                super::view::relationship_icon(&mut self.window, self.relationship);
            }
        }
    }

    pub fn blend(&self, now_ms: f64) -> f64 {
        self.fade.blend(now_ms)
    }
}

fn resize_height(window: &mut Window, height: i32) {
    if let Some(border) = window.node_mut(BORDER) {
        border.rect.h = height;
    }
    if &*window.root.name != BORDER {
        window.root.rect.h = height;
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn fading_names_leave_after_the_delay() {
        let shown = |fading| Shown { index: 1, user_id: 7, name: DisplayName::plain("Ana"), kind: UnitKind::User, fading, relationship: 0 };
        let other = NameTag::new(&Node::default(), shown(Fading::Fades), 1000.0);
        assert_eq!(other.blend(3000.0), 1.0);
        assert_eq!(other.blend(4250.0), 0.5);
        assert!(other.blend(4600.0) <= 0.0);
        let own = NameTag::new(&Node::default(), shown(Fading::Stays), 1000.0);
        assert_eq!(own.blend(9000.0), 1.0);
    }

    #[test]
    fn friend_names_are_green_and_stay_longer() {
        let shown = Shown { index: 3, user_id: 9, name: DisplayName::plain("Leo"), kind: UnitKind::User, fading: Fading::Fades, relationship: 0 };
        let tag = NameTag::new(&Node::default(), shown, 0.0).friend();
        assert_eq!(tag.window.root.color, Some(FRIEND_COLOR));
        assert_eq!(tag.blend(7000.0), 1.0);
        assert_eq!(tag.blend(8250.0), 0.5);
    }

    #[test]
    fn the_mark_of_the_launcher_comes_and_goes_and_never_takes_the_place_of_a_heart() {
        let tag = |relationship| {
            let shown =
                Shown { index: 3, user_id: 9, name: DisplayName::plain("Leo"), kind: UnitKind::User, fading: Fading::Fades, relationship };
            NameTag::new(&Node { name: "relationship_status".into(), ..Node::default() }, shown, 0.0)
        };
        let icon = |tag: &NameTag| tag.window.root.var("asset_uri").map(str::to_owned);
        let (mut friend, mut love) = (tag(0), tag(1));
        let before = icon(&friend);
        friend.mark(true);
        love.mark(true);
        assert_eq!(
            (icon(&friend).as_deref(), icon(&love).as_deref()),
            (Some(crate::additions::LAUNCHER_MARK), Some("relationship_status_heart"))
        );
        friend.mark(false);
        assert_eq!(icon(&friend), before);
    }

    #[test]
    fn pets_rest_closer_to_their_head() {
        let pet = NameTag::new(&Node::default(), Shown { index: 2, user_id: 8, name: DisplayName::plain("Rex"), kind: UnitKind::Pet, fading: Fading::Fades, relationship: 0 }, 0.0);
        assert_eq!(pet.clearance, PET_OFFSET);
    }
}
