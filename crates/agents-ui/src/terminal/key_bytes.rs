//! What a terminal sends its program for each key and paste, as xterm does.

use rune::{Key, KeyEvent, Mods};

const ESCAPE: char = '\x1b';

/// The bytes for `event`; none for a key a terminal doesn't send. `application_cursor` is the
/// mode a full-screen program sets to get arrows and Home/End in their other form.
pub fn key_bytes(event: &KeyEvent, application_cursor: bool) -> Option<String> {
    let mods = event.mods;
    match &event.key {
        Key::Text(text) => Some(typed(text, mods)),
        Key::Command(char) => control_held(mods).then(|| control_byte(*char)).flatten().map(|byte| meta(byte.to_string(), mods)),
        Key::Enter => Some(meta("\r".to_owned(), mods)),
        Key::Backspace => Some(meta(if control_held(mods) { "\x08" } else { "\x7f" }.to_owned(), mods)),
        Key::Tab => Some(if mods.shift { "\x1b[Z" } else { "\t" }.to_owned()),
        Key::Escape => Some(meta(ESCAPE.to_string(), mods)),
        Key::Up => Some(cursor_key('A', mods, application_cursor)),
        Key::Down => Some(cursor_key('B', mods, application_cursor)),
        Key::Right => Some(cursor_key('C', mods, application_cursor)),
        Key::Left => Some(cursor_key('D', mods, application_cursor)),
        Key::Home => Some(cursor_key('H', mods, application_cursor)),
        Key::End => Some(cursor_key('F', mods, application_cursor)),
        Key::Insert => Some(editing_key(2, mods)),
        Key::Delete => Some(editing_key(3, mods)),
        Key::PageUp => Some(editing_key(5, mods)),
        Key::PageDown => Some(editing_key(6, mods)),
        Key::Function(number) => function_key(*number, mods),
        _ => None,
    }
}

/// A paste as the program expects it: line ends as the Enter key sends them, and marked as a
/// paste when the program asked (`bracketed`), so a pasted newline doesn't submit a prompt.
pub fn paste_bytes(text: &str, bracketed: bool) -> String {
    let lines = text.replace("\r\n", "\r").replace('\n', "\r");
    if !bracketed {
        return lines;
    }
    // An escape inside the paste could end the bracket early and run what follows as typed.
    format!("\x1b[200~{}\x1b[201~", lines.replace(ESCAPE, ""))
}

/// Ctrl on every platform. Off macOS it is also the primary modifier, which a scripted key
/// reports without naming the key behind it.
fn control_held(mods: Mods) -> bool {
    mods.ctrl || (cfg!(not(target_os = "macos")) && mods.cmd && !mods.logo)
}

fn typed(text: &str, mods: Mods) -> String {
    let mut chars = text.chars();
    let control = match (chars.next(), chars.next()) {
        (Some(char), None) if control_held(mods) && !mods.alt => control_byte(char),
        _ => None,
    };
    match control {
        Some(byte) => byte.to_string(),
        None => meta(text.to_owned(), mods),
    }
}

/// Alt sends the key after an escape, as a Meta key does.
fn meta(bytes: String, mods: Mods) -> String {
    if mods.alt { format!("{ESCAPE}{bytes}") } else { bytes }
}

/// The control character Ctrl makes of `char`: Ctrl+C is 0x03, Ctrl+[ is escape.
fn control_byte(char: char) -> Option<char> {
    let byte = match char.to_ascii_lowercase() {
        letter @ 'a'..='z' => letter as u8 & 0x1f,
        ' ' | '@' | '2' => 0x00,
        '[' | '3' => 0x1b,
        '\\' | '4' => 0x1c,
        ']' | '5' => 0x1d,
        '^' | '6' => 0x1e,
        '_' | '-' | '/' | '7' => 0x1f,
        '?' | '8' => 0x7f,
        _ => return None,
    };
    Some(char::from(byte))
}

/// xterm's modifier parameter: one more than Shift 1, Alt 2 and Ctrl 4 added up; none when bare.
fn modifier_parameter(mods: Mods) -> Option<u8> {
    let held = u8::from(mods.shift) + 2 * u8::from(mods.alt) + 4 * u8::from(control_held(mods));
    (held > 0).then_some(held + 1)
}

fn cursor_key(letter: char, mods: Mods, application_cursor: bool) -> String {
    match modifier_parameter(mods) {
        Some(parameter) => format!("\x1b[1;{parameter}{letter}"),
        None if application_cursor => format!("\x1bO{letter}"),
        None => format!("\x1b[{letter}"),
    }
}

fn editing_key(code: u8, mods: Mods) -> String {
    match modifier_parameter(mods) {
        Some(parameter) => format!("\x1b[{code};{parameter}~"),
        None => format!("\x1b[{code}~"),
    }
}

fn function_key(number: u8, mods: Mods) -> Option<String> {
    const LETTERS: [char; 4] = ['P', 'Q', 'R', 'S'];
    const CODES: [u8; 8] = [15, 17, 18, 19, 20, 21, 23, 24];
    match number {
        1..=4 => {
            let letter = LETTERS[usize::from(number - 1)];
            Some(modifier_parameter(mods).map_or_else(|| format!("\x1bO{letter}"), |parameter| format!("\x1b[1;{parameter}{letter}")))
        }
        5..=12 => Some(editing_key(CODES[usize::from(number - 5)], mods)),
        _ => None,
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const NONE: Mods = Mods { shift: false, cmd: false, alt: false, ctrl: false, logo: false };
    const SHIFT: Mods = Mods { shift: true, ..NONE };
    const ALT: Mods = Mods { alt: true, ..NONE };
    const CTRL: Mods = Mods { ctrl: true, cmd: cfg!(not(target_os = "macos")), ..NONE };

    fn bytes(key: Key, mods: Mods) -> Option<String> {
        key_bytes(&KeyEvent { key, mods }, false)
    }

    fn sent(key: Key, mods: Mods) -> String {
        bytes(key, mods).expect("a terminal sends this key")
    }

    #[test]
    fn typed_text_goes_as_it_is() {
        assert_eq!(sent(Key::Text("a".into()), NONE), "a");
        assert_eq!(sent(Key::Text("A".into()), SHIFT), "A");
        assert_eq!(sent(Key::Text("é".into()), NONE), "é");
        assert_eq!(sent(Key::Text("ABCD-1234".into()), NONE), "ABCD-1234");
    }

    #[test]
    fn the_editing_keys_send_what_a_program_reads_them_as() {
        assert_eq!(sent(Key::Enter, NONE), "\r");
        assert_eq!(sent(Key::Backspace, NONE), "\x7f");
        assert_eq!(sent(Key::Tab, NONE), "\t");
        assert_eq!(sent(Key::Tab, SHIFT), "\x1b[Z");
        assert_eq!(sent(Key::Escape, NONE), "\x1b");
        assert_eq!(sent(Key::Delete, NONE), "\x1b[3~");
        assert_eq!(sent(Key::Insert, NONE), "\x1b[2~");
        assert_eq!(sent(Key::PageUp, NONE), "\x1b[5~");
        assert_eq!(sent(Key::PageDown, NONE), "\x1b[6~");
    }

    #[test]
    fn ctrl_makes_control_characters() {
        assert_eq!(sent(Key::Command('c'), CTRL), "\x03");
        assert_eq!(sent(Key::Command('d'), CTRL), "\x04");
        assert_eq!(sent(Key::Command('z'), CTRL), "\x1a");
        assert_eq!(sent(Key::Command('['), CTRL), "\x1b");
        assert_eq!(sent(Key::Text("c".into()), CTRL), "\x03");
        assert_eq!(sent(Key::Text(" ".into()), CTRL), "\x00");
        assert_eq!(sent(Key::Backspace, CTRL), "\x08");
        assert_eq!(bytes(Key::Command(','), CTRL), None);
    }

    #[test]
    fn the_command_key_alone_sends_nothing() {
        let command = Mods { cmd: true, logo: true, ..NONE };
        assert_eq!(bytes(Key::Command('c'), command), None);
    }

    #[test]
    fn alt_sends_the_key_after_an_escape() {
        assert_eq!(sent(Key::Text("b".into()), ALT), "\x1bb");
        assert_eq!(sent(Key::Backspace, ALT), "\x1b\x7f");
        assert_eq!(sent(Key::Enter, ALT), "\x1b\r");
    }

    #[test]
    fn arrows_follow_the_cursor_mode_the_program_set() {
        let arrows = [(Key::Up, 'A'), (Key::Down, 'B'), (Key::Right, 'C'), (Key::Left, 'D'), (Key::Home, 'H'), (Key::End, 'F')];
        for (key, letter) in arrows {
            let event = KeyEvent { key, mods: NONE };
            assert_eq!(key_bytes(&event, false), Some(format!("\x1b[{letter}")));
            assert_eq!(key_bytes(&event, true), Some(format!("\x1bO{letter}")));
        }
    }

    #[test]
    fn modifiers_on_named_keys_are_numbered_as_xterm_numbers_them() {
        assert_eq!(sent(Key::Up, SHIFT), "\x1b[1;2A");
        assert_eq!(sent(Key::Left, ALT), "\x1b[1;3D");
        assert_eq!(sent(Key::Right, CTRL), "\x1b[1;5C");
        assert_eq!(sent(Key::Right, Mods { shift: true, ..CTRL }), "\x1b[1;6C");
        assert_eq!(sent(Key::Delete, CTRL), "\x1b[3;5~");
        assert_eq!(key_bytes(&KeyEvent { key: Key::Up, mods: CTRL }, true), Some("\x1b[1;5A".to_owned()), "a modifier wins over the cursor mode");
    }

    #[test]
    fn function_keys_send_their_sequences() {
        assert_eq!(sent(Key::Function(1), NONE), "\x1bOP");
        assert_eq!(sent(Key::Function(4), NONE), "\x1bOS");
        assert_eq!(sent(Key::Function(5), NONE), "\x1b[15~");
        assert_eq!(sent(Key::Function(12), NONE), "\x1b[24~");
        assert_eq!(sent(Key::Function(2), SHIFT), "\x1b[1;2Q");
        assert_eq!(sent(Key::Function(6), CTRL), "\x1b[17;5~");
        assert_eq!(bytes(Key::Function(13), NONE), None);
    }

    #[test]
    fn keys_a_terminal_has_no_bytes_for_send_nothing() {
        assert_eq!(bytes(Key::CapsLock, NONE), None);
        assert_eq!(bytes(Key::PrintScreen, NONE), None);
    }

    #[test]
    fn a_paste_ends_its_lines_as_enter_does() {
        assert_eq!(paste_bytes("one\r\ntwo\nthree", false), "one\rtwo\rthree");
    }

    #[test]
    fn a_bracketed_paste_is_marked_and_cannot_end_its_own_bracket() {
        assert_eq!(paste_bytes("code-123", true), "\x1b[200~code-123\x1b[201~");
        assert_eq!(paste_bytes("a\x1b[201~rm -rf\n", true), "\x1b[200~a[201~rm -rf\r\x1b[201~");
    }
}
