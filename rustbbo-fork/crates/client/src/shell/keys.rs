use ui::edit::Key as EditKey;
use winit::event::KeyEvent;
use winit::keyboard::{Key, KeyCode, NamedKey, PhysicalKey};

use crate::engine::keybinds;

const DIGITS: [KeyCode; 10] = [
    KeyCode::Digit0,
    KeyCode::Digit1,
    KeyCode::Digit2,
    KeyCode::Digit3,
    KeyCode::Digit4,
    KeyCode::Digit5,
    KeyCode::Digit6,
    KeyCode::Digit7,
    KeyCode::Digit8,
    KeyCode::Digit9,
];

fn digit(place: PhysicalKey) -> Option<i32> {
    let PhysicalKey::Code(place) = place else { return None };
    (i32::from(b'0')..).zip(DIGITS).find(|(_, digit)| *digit == place).map(|(code, _)| code)
}

pub fn key_code(key: &Key, place: PhysicalKey) -> Option<i32> {
    digit(place).or_else(|| written_code(key))
}

fn written_code(key: &Key) -> Option<i32> {
    match key {
        Key::Named(NamedKey::Enter) => Some(13),
        Key::Named(NamedKey::Space) => Some(32),
        Key::Named(NamedKey::ArrowLeft) => Some(37),
        Key::Named(NamedKey::ArrowUp) => Some(38),
        Key::Named(NamedKey::ArrowRight) => Some(39),
        Key::Named(NamedKey::ArrowDown) => Some(40),
        Key::Character(c) => {
            let mut chars = c.chars();
            let ch = chars.next().filter(|_| chars.next().is_none())?.to_ascii_uppercase();
            (ch.is_ascii_uppercase() || ch.is_ascii_digit()).then_some(ch as i32)
        }
        _ => None,
    }
}

fn function_key(key: NamedKey) -> Option<u8> {
    const KEYS: [NamedKey; 12] = [
        NamedKey::F1,
        NamedKey::F2,
        NamedKey::F3,
        NamedKey::F4,
        NamedKey::F5,
        NamedKey::F6,
        NamedKey::F7,
        NamedKey::F8,
        NamedKey::F9,
        NamedKey::F10,
        NamedKey::F11,
        NamedKey::F12,
    ];
    KEYS.iter().zip(1..).find(|(named, _)| **named == key).map(|(_, number)| number)
}

fn bound_key(key: &Key) -> Option<keybinds::Key> {
    match key {
        Key::Named(NamedKey::Escape) => Some(keybinds::Key::Escape),
        Key::Named(NamedKey::Enter) => Some(keybinds::Key::Enter),
        Key::Named(NamedKey::Tab) => Some(keybinds::Key::Tab),
        Key::Named(NamedKey::Backspace) => Some(keybinds::Key::Erase),
        Key::Named(NamedKey::Delete) => Some(keybinds::Key::Delete),
        Key::Named(NamedKey::Insert) => Some(keybinds::Key::Insert),
        Key::Named(NamedKey::Space) => Some(keybinds::Key::Space),
        Key::Named(NamedKey::Home) => Some(keybinds::Key::Home),
        Key::Named(NamedKey::End) => Some(keybinds::Key::End),
        Key::Named(NamedKey::PageUp) => Some(keybinds::Key::PageUp),
        Key::Named(NamedKey::PageDown) => Some(keybinds::Key::PageDown),
        Key::Named(NamedKey::ArrowUp) => Some(keybinds::Key::Up),
        Key::Named(NamedKey::ArrowDown) => Some(keybinds::Key::Down),
        Key::Named(NamedKey::ArrowLeft) => Some(keybinds::Key::Left),
        Key::Named(NamedKey::ArrowRight) => Some(keybinds::Key::Right),
        Key::Named(NamedKey::Control) => Some(keybinds::Key::Ctrl),
        Key::Named(NamedKey::Alt) => Some(keybinds::Key::Alt),
        Key::Named(NamedKey::Shift) => Some(keybinds::Key::Shift),
        Key::Named(named) => function_key(*named).map(keybinds::Key::Function),
        Key::Character(c) => {
            let mut chars = c.chars();
            chars.next().filter(|_| chars.next().is_none()).map(keybinds::Key::Char)
        }
        _ => None,
    }
}

#[cfg(target_os = "macos")]
pub fn chord_key(event: &KeyEvent, alt: bool) -> Option<keybinds::Key> {
    use winit::platform::modifier_supplement::KeyEventExtModifierSupplement;
    bound_key(&if alt { event.key_without_modifiers() } else { event.logical_key.clone() })
}

#[cfg(not(target_os = "macos"))]
pub fn chord_key(event: &KeyEvent, _alt: bool) -> Option<keybinds::Key> {
    bound_key(&event.logical_key)
}

pub fn edit_key(key: &Key, shortcut: bool) -> Option<EditKey> {
    match key {
        Key::Named(NamedKey::ArrowLeft) => Some(EditKey::Left),
        Key::Named(NamedKey::ArrowRight) => Some(EditKey::Right),
        Key::Named(NamedKey::ArrowUp) => Some(EditKey::Up),
        Key::Named(NamedKey::ArrowDown) => Some(EditKey::Down),
        Key::Named(NamedKey::Home) => Some(EditKey::Home),
        Key::Named(NamedKey::End) => Some(EditKey::End),
        Key::Named(NamedKey::Backspace) => Some(EditKey::Backspace),
        Key::Named(NamedKey::Delete) => Some(EditKey::Delete),
        Key::Character(c) if shortcut => match c.to_ascii_lowercase().as_str() {
            "a" => Some(EditKey::SelectAll),
            "c" => Some(EditKey::Copy),
            "x" => Some(EditKey::Cut),
            _ => None,
        },
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_row_of_numbers_has_the_same_code_whatever_it_writes() {
        let code = |written: &str, place| key_code(&Key::Character(written.into()), PhysicalKey::Code(place));
        for written in ["1", "&", "!"] {
            assert_eq!(code(written, KeyCode::Digit1), Some(49), "{written}");
        }
        assert_eq!((code("\u{e0}", KeyCode::Digit0), code("7", KeyCode::Numpad7)), (Some(48), Some(55)));
        assert_eq!((code("z", KeyCode::KeyW), code("&", KeyCode::KeyK)), (Some(90), None), "a letter is the one it writes");
    }
}
