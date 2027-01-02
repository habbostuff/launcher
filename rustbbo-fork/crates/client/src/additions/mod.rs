mod icons;
mod menu;
mod neon;
mod pictures;
mod portrait;
mod stand;
mod views;

pub use self::icons::{CALL, RADIO, ToolbarAddition, ToolbarAdditions};
pub use self::menu::{FriendMenu, MenuAdditions, MenuOwner, menu_label};
pub use self::neon::{Doing, LAUNCHER_MARK, Neons};
pub use self::pictures::{
    CALL_ICON, CALL_LOCKED_ICON, PLUGINS_BUTTON_ICON, PLUGINS_ICON, RADIO_ICON, RADIO_LOCKED_ICON, TURN_ICON, adopt_launcher_pictures,
    adopt_pictures,
};
pub use self::portrait::{AddedPortrait, PORTRAIT};
pub use self::stand::{ShownProfile, Stand, StandRoom};
pub use self::views::{AddedTab, AddedTabs, Bitmap, touched};

pub const PLUGINS_LINK: &str = "plugins/open";
pub const CATALOGUE_LINK: &str = "plugins/catalogue";

#[derive(Default)]
pub struct Additions {
    pub toolbar: ToolbarAdditions,
    pub menu: MenuAdditions,
    pub friend_menu: MenuAdditions,
    pub settings: AddedTabs,
    pub stand: StandRoom,
    pub portrait: AddedPortrait,
    pub neons: Neons,
    pub profile: Option<ShownProfile>,
    pub bar: ui::window::Look,
    pub is_for_developers: bool,
    pub plugins_title: Option<&'static str>,
}

#[derive(Debug, Clone, PartialEq)]
pub enum AdditionUse {
    Icon(u32),
    MenuChanged(MenuOwner),
    MenuEntry(usize),
    MenuPage(i32),
    MenuCall(i32),
    MenuHide(i32),
    FriendMenuAsked(FriendMenu),
    FriendEntry(usize),
    TabTurned,
    Pressed { name: String, at: ui::skin::Rect, x: i32 },
    Clicked { name: String, at: ui::skin::Rect },
}
