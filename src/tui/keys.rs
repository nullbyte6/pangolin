//! Conversion of keys to the sequences that terminal programs expect.

use ratatui::crossterm::event::{KeyCode, KeyEvent, KeyModifiers};

/// Returns the bytes that a terminal sends for a key, or nothing if it has none.
pub fn encode(key: KeyEvent) -> Vec<u8> {
    let shift: bool = key.modifiers.contains(KeyModifiers::SHIFT);
    let alt: bool = key.modifiers.contains(KeyModifiers::ALT);
    let control: bool = key.modifiers.contains(KeyModifiers::CONTROL);
    let modifier: u8 = 1 + u8::from(shift) + 2 * u8::from(alt) + 4 * u8::from(control);
    let simple: Vec<u8> = match key.code {
        KeyCode::Char(character) => return text(character, alt, control),
        KeyCode::Up => return letter(b'A', modifier),
        KeyCode::Down => return letter(b'B', modifier),
        KeyCode::Right => return letter(b'C', modifier),
        KeyCode::Left => return letter(b'D', modifier),
        KeyCode::Home => return letter(b'H', modifier),
        KeyCode::End => return letter(b'F', modifier),
        KeyCode::Insert => return number(2, modifier),
        KeyCode::Delete => return number(3, modifier),
        KeyCode::PageUp => return number(5, modifier),
        KeyCode::PageDown => return number(6, modifier),
        KeyCode::F(index) => return function(index, modifier),
        KeyCode::BackTab => return b"\x1b[Z".to_vec(),
        KeyCode::Enter => vec![b'\r'],
        KeyCode::Tab => vec![b'\t'],
        KeyCode::Esc => vec![0x1B],
        KeyCode::Backspace if control => vec![0x08],
        KeyCode::Backspace => vec![0x7F],
        _ => return Vec::new(),
    };
    prefix(simple, alt)
}

/// Encodes a character. Control and Alt together are AltGr when they produce a symbol.
fn text(character: char, alt: bool, control: bool) -> Vec<u8> {
    let plain: Vec<u8> = character.to_string().into_bytes();
    if control && alt && !character.is_ascii_alphabetic() {
        return plain;
    }
    if !control {
        return prefix(plain, alt);
    }
    match character.to_ascii_uppercase() {
        ' ' => prefix(vec![0], alt),
        upper @ '@'..='_' => prefix(vec![upper as u8 & 0x1F], alt),
        _ => prefix(plain, alt),
    }
}

/// Puts an escape in front of the keys pressed with Alt.
fn prefix(mut bytes: Vec<u8>, alt: bool) -> Vec<u8> {
    if alt {
        bytes.insert(0, 0x1B);
    }
    bytes
}

/// Encodes a key identified by a letter.
fn letter(letter: u8, modifier: u8) -> Vec<u8> {
    let letter: char = char::from(letter);
    if modifier == 1 {
        return format!("\x1b[{letter}").into_bytes();
    }
    format!("\x1b[1;{modifier}{letter}").into_bytes()
}

/// Encodes a key identified by a number.
fn number(number: u8, modifier: u8) -> Vec<u8> {
    if modifier == 1 {
        return format!("\x1b[{number}~").into_bytes();
    }
    format!("\x1b[{number};{modifier}~").into_bytes()
}

/// Encodes a function key.
fn function(index: u8, modifier: u8) -> Vec<u8> {
    match index {
        1..=4 if modifier == 1 => vec![0x1B, b'O', b'O' + index],
        1..=4 => letter(b'O' + index, modifier),
        5 => number(15, modifier),
        6..=10 => number(index + 11, modifier),
        11..=12 => number(index + 12, modifier),
        _ => Vec::new(),
    }
}
