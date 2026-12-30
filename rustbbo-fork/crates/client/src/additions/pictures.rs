use assets::image::decode_png_premultiplied;

use crate::engine::assets::{AssetStore, Decoded};

pub const PLUGINS_ICON: &str = "plugins_icon";
pub const PLUGINS_BUTTON_ICON: &str = "plugins_button_icon";
pub const RADIO_ICON: &str = "radio_icon";
pub const TURN_ICON: &str = "portrait_turn";
pub const CALL_ICON: &str = "call_phone";
pub const RADIO_LOCKED_ICON: &str = "radio_locked_icon";
pub const CALL_LOCKED_ICON: &str = "call_phone_locked";

const PICTURES: [(&str, &[u8]); 2] = [
    (PLUGINS_ICON, include_bytes!("../../branding/plugins.png")),
    (PLUGINS_BUTTON_ICON, include_bytes!("../../branding/plugins_button.png")),
];

const LAUNCHER_PICTURES: [(&str, &[u8]); 22] = [
    (RADIO_ICON, include_bytes!("../../branding/radio.png")),
    (TURN_ICON, include_bytes!("../../branding/portrait_turn.png")),
    (CALL_ICON, include_bytes!("../../branding/call/phone.png")),
    (RADIO_LOCKED_ICON, include_bytes!("../../branding/radio_locked.png")),
    (CALL_LOCKED_ICON, include_bytes!("../../branding/call/phone_locked.png")),
    ("moderation_locked", include_bytes!("../../branding/moderation/locked.png")),
    ("moderation_logo", include_bytes!("../../branding/moderation/logo.png")),
    ("call_square_out", include_bytes!("../../branding/call/square_out.png")),
    ("call_square_open", include_bytes!("../../branding/call/square_open.png")),
    ("call_square_muted", include_bytes!("../../branding/call/square_muted.png")),
    ("call_square_talking", include_bytes!("../../branding/call/square_talking.png")),
    ("call_square_waiting", include_bytes!("../../branding/call/square_waiting.png")),
    ("call_fold_open", include_bytes!("../../branding/call/fold_open.png")),
    ("call_fold_closed", include_bytes!("../../branding/call/fold_closed.png")),
    ("call_fold_back", include_bytes!("../../branding/call/fold_back.png")),
    ("call_sound", include_bytes!("../../branding/call/sound.png")),
    ("call_sound_off", include_bytes!("../../branding/call/sound_off.png")),
    ("call_invite", include_bytes!("../../branding/call/invite.png")),
    ("call_leave", include_bytes!("../../branding/call/leave.png")),
    ("call_row_call", include_bytes!("../../branding/call/row_call.png")),
    ("call_row_muted", include_bytes!("../../branding/call/row_muted.png")),
    ("call_row_silenced", include_bytes!("../../branding/call/row_silenced.png")),
];

pub fn adopt_pictures(assets: &mut AssetStore) {
    adopt(assets, &PICTURES);
}

pub fn adopt_launcher_pictures(assets: &mut AssetStore) {
    adopt(assets, &LAUNCHER_PICTURES);
}

pub(super) fn adopt(assets: &mut AssetStore, pictures: &[(&str, &[u8])]) {
    for (name, png) in pictures {
        match decode_png_premultiplied(png) {
            Ok(image) => assets.keep(name, Decoded::Image(image)),
            Err(e) => log::warn!("the picture {name} is not valid: {e}"),
        }
    }
}
