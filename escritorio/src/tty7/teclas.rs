// Tomado de tty7 (https://github.com/l0ng-ai/tty7, Apache-2.0; ver LICENSE en esta carpeta). Modificado: quedó solo la
// codificación clásica de xterm (sin el protocolo de kitty, sin macOS y sin ConPTY), que es la que usa la ventana actual.
use alacritty_terminal::term::TermMode;

#[derive(Clone, Copy, Default)]
pub struct KeyFlags {
    /// DECCKM: con esto prendido, ncurses solo reconoce las flechas en su forma SS3.
    app_cursor: bool,
}

impl KeyFlags {
    pub fn from_mode(mode: &TermMode) -> Self {
        Self {
            app_cursor: mode.contains(TermMode::APP_CURSOR),
        }
    }
}

/// xterm's modifier parameter: 1 plus a bitmask of shift/alt/control. The
/// platform (cmd) modifier has no xterm encoding and is deliberately left out.
fn xterm_mods(m: &gpui::Modifiers) -> u32 {
    1 + u32::from(m.shift) + 2 * u32::from(m.alt) + 4 * u32::from(m.control)
}

/// The cursor, editing and function keys, encoded the way `xterm-256color`'s terminfo
/// says they are — which is what we advertise in `$TERM`, and what ncurses
/// matches against byte for byte.
///
/// Unmodified, the letter keys follow DECCKM: `CSI A` normally, `SS3 A` once
/// the app has turned on application cursor keys (`smkx`). Modified, they are
/// always the `CSI 1;<mods>A` form — xterm ignores DECCKM there, and so does
/// terminfo (`kUP3=\E[1;3A` and friends).
fn functional_key(key: &str, mods: u32, app_cursor: bool) -> Option<Vec<u8>> {
    let letter = match key {
        "up" => Some('A'),
        "down" => Some('B'),
        "right" => Some('C'),
        "left" => Some('D'),
        "home" => Some('H'),
        "end" => Some('F'),
        _ => None,
    };
    if let Some(l) = letter {
        let s = match (mods, app_cursor) {
            (1, false) => format!("\x1b[{l}"),
            (1, true) => format!("\x1bO{l}"),
            _ => format!("\x1b[1;{mods}{l}"),
        };
        return Some(s.into_bytes());
    }
    if let Some(form) = function_key(key) {
        let s = match form {
            // `kf1=\EOP` .. `kf4=\EOS`, and modified the `CSI 1;<mods>` form
            // the cursor keys use — terminfo spells Shift+F1 `kf13=\E[1;2P`.
            // DECCKM has no say here: unlike `kcuu1`, `kf1` is SS3 under both
            // `smkx` and `rmkx`.
            FunctionKey::Ss3(l) if mods == 1 => format!("\x1bO{l}"),
            FunctionKey::Ss3(l) => format!("\x1b[1;{mods}{l}"),
            FunctionKey::Tilde(n) if mods == 1 => format!("\x1b[{n}~"),
            FunctionKey::Tilde(n) => format!("\x1b[{n};{mods}~"),
        };
        return Some(s.into_bytes());
    }
    let num = match key {
        "insert" => Some(2u32),
        "delete" => Some(3),
        "pageup" => Some(5),
        "pagedown" => Some(6),
        _ => None,
    };
    if let Some(n) = num {
        let s = if mods != 1 {
            format!("\x1b[{n};{mods}~")
        } else {
            format!("\x1b[{n}~")
        };
        return Some(s.into_bytes());
    }
    None
}

/// The two shapes `xterm-256color` gives a function key.
enum FunctionKey {
    /// `SS3 <letter>` unmodified, `CSI 1;<mods> <letter>` with a modifier.
    Ss3(char),
    /// `CSI <n> ~`, or `CSI <n>;<mods> ~` with a modifier.
    Tilde(u32),
}

/// `f1`..`f12` — the name gpui gives these keys on all three platforms, and
/// the range `xterm-256color` gives a key of its own.
///
/// The numbering is the PC-style table xterm has used since patch #94 and the
/// one `kf5`..`kf12` spell: it starts at 15 and skips both 16 and 22, because
/// those two were DEC's "do" and "help" on the VT220 keypad. Guessing a
/// contiguous run here is the classic way to make F6 arrive as F5.
///
/// This deliberately stops at F12. In the entry we advertise, `kf13` onwards
/// are not further keys — they are the *modified* forms of F1..F8 (`kf13` is
/// `\E[1;2P`, Shift+F1), which the `mods` parameter above already produces.
/// A physical F13 therefore has no encoding of its own under this `$TERM`;
/// sending the VT220 `\E[25~` for it would hand ncurses a sequence its own
/// table reads back as Shift+F1, which is worse than sending nothing.
/// `kitty_function_key` picks them up for the one protocol that *can* name
/// them without that clash.
fn function_key(key: &str) -> Option<FunctionKey> {
    Some(match key {
        "f1" => FunctionKey::Ss3('P'),
        "f2" => FunctionKey::Ss3('Q'),
        "f3" => FunctionKey::Ss3('R'),
        "f4" => FunctionKey::Ss3('S'),
        "f5" => FunctionKey::Tilde(15),
        "f6" => FunctionKey::Tilde(17),
        "f7" => FunctionKey::Tilde(18),
        "f8" => FunctionKey::Tilde(19),
        "f9" => FunctionKey::Tilde(20),
        "f10" => FunctionKey::Tilde(21),
        "f11" => FunctionKey::Tilde(23),
        "f12" => FunctionKey::Tilde(24),
        _ => return None,
    })
}

/// The C0 control byte a `Ctrl+<key>` chord stands for, or `None` when the
/// chord is not a control code at all.
///
/// The letters fold onto `0x01..=0x1A` — `Ctrl+A` is 1, `Ctrl+Z` is 26 — which
/// is the whole alphabet in one line instead of twenty-six. The rest is the
/// VT-220 table (chapter 3.2.5): the digits 2..8, and beside each the
/// punctuation that shares its key, because `Ctrl+^` is typed as Ctrl+Shift+6
/// and every platform hands that over as `^` with the Shift already spent.
///
/// `Ctrl+/` is not in that table. xterm and every terminal since encode it as
/// US and editors bind against it — vim's `<C-/>` — but unlike `Ctrl+[` and
/// its neighbours no keyboard layer folds it into a control byte for us, so it
/// has to be spelled out here. `Ctrl+-` is deliberately absent: off macOS that
/// is Decrease Font Size, and the chord this table owes readline's undo is
/// `Ctrl+_`, which arrives as `_`.
fn ctrl_c0(key: &str) -> Option<u8> {
    if let [b] = key.as_bytes()
        && b.is_ascii_alphabetic()
    {
        return Some(b.to_ascii_uppercase() & 0x1f);
    }
    Some(match key {
        "space" | "2" | "@" => 0x00,
        "3" | "[" => 0x1b,
        "4" | "\\" => 0x1c,
        "5" | "]" => 0x1d,
        "6" | "^" => 0x1e,
        "7" | "_" | "/" => 0x1f,
        "8" | "?" => 0x7f,
        _ => return None,
    })
}

pub fn keystroke_to_bytes(ks: &gpui::Keystroke, flags: KeyFlags) -> Option<Vec<u8>> {
    let m = &ks.modifiers;
    let key = ks.key.as_str();

    if m.control
        && !m.platform
        && let Some(b) = ctrl_c0(key)
    {
        if m.alt {
            return Some(vec![0x1b, b]);
        }
        return Some(vec![b]);
    }

    if let Some(seq) = functional_key(key, xterm_mods(m), flags.app_cursor) {
        return Some(seq);
    }

    let seq: Option<&[u8]> = match key {
        "enter" => Some(b"\r"),
        "tab" => Some(b"\t"),
        "backspace" => Some(b"\x7f"),
        "escape" => Some(b"\x1b"),
        _ => None,
    };
    if let Some(seq) = seq {
        if m.alt {
            let mut v = vec![0x1b];
            v.extend_from_slice(seq);
            return Some(v);
        }
        return Some(seq.to_vec());
    }

    if m.platform {
        return None;
    }
    if let Some(ch) = &ks.key_char
        && !ch.is_empty()
    {
        let mut v = Vec::new();
        if m.alt {
            v.push(0x1b);
        }
        v.extend_from_slice(ch.as_bytes());
        return Some(v);
    }
    None
}
