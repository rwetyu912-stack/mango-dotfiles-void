use std::os::fd::OwnedFd;

use xkbcommon::xkb::{self, keysyms as ks};

pub struct Keyboard {
    ctx: xkb::Context,
    state: Option<xkb::State>,
}

impl Keyboard {
    pub fn new_empty() -> Self {
        Self {
            ctx: xkb::Context::new(xkb::CONTEXT_NO_FLAGS),
            state: None,
        }
    }

    pub fn set_keymap_fd(&mut self, fd: OwnedFd, size: usize, format: u32) -> bool {
        let keymap = match unsafe {
            xkb::Keymap::new_from_fd(&self.ctx, fd, size, format, xkb::KEYMAP_COMPILE_NO_FLAGS)
        } {
            Ok(Some(km)) => km,
            _ => return false,
        };
        self.state = Some(xkb::State::new(&keymap));
        true
    }

    pub fn set_mask(&mut self, depressed: u32, latched: u32, locked: u32, group: u32) {
        if let Some(state) = self.state.as_mut() {
            state.update_mask(depressed, latched, locked, 0, 0, group);
        }
    }

    pub fn mod_active(&self, name: &str) -> bool {
        self.state
            .as_ref()
            .map(|s| s.mod_name_is_active(name, xkb::STATE_MODS_EFFECTIVE))
            .unwrap_or(false)
    }

    pub fn mouse_mods(&self) -> u8 {
        let shift = self.mod_active("Shift") as u8;
        let alt = self.mod_active("Mod1") as u8;
        let ctrl = self.mod_active("Control") as u8;
        shift * 4 + alt * 8 + ctrl * 16
    }

    pub fn key_sym(&self, keycode: u32) -> u32 {
        self.state
            .as_ref()
            .map(|s| u32::from(s.key_get_one_sym(xkb::Keycode::new(keycode))))
            .unwrap_or(0)
    }

    pub fn text(&self, keycode: u32) -> Option<String> {
        let state = self.state.as_ref()?;
        if self.mod_active("Control") || self.mod_active("Mod1") || self.mod_active("Mod4") {
            return None;
        }
        let text = state.key_get_utf8(xkb::Keycode::new(keycode));
        if text.is_empty() { None } else { Some(text) }
    }

    pub fn zoom_action(&self, keycode: u32) -> Option<i8> {
        if !self.mod_active("Control") || !self.mod_active("Shift") || self.mod_active("Mod1") {
            return None;
        }
        let sym = self.key_sym(keycode);
        match sym {
            ks::KEY_plus | ks::KEY_equal | ks::KEY_KP_Add => Some(1),
            ks::KEY_minus | ks::KEY_underscore | ks::KEY_KP_Subtract => Some(-1),
            ks::KEY_0 | ks::KEY_KP_0 => Some(0),
            _ => None,
        }
    }

    pub fn scroll_dir(&self, keycode: u32) -> Option<bool> {
        let state = self.state.as_ref()?;
        if !self.mod_active("Shift")
            || self.mod_active("Control")
            || self.mod_active("Mod1")
            || self.mod_active("Mod4")
        {
            return None;
        }
        let sym: u32 = u32::from(state.key_get_one_sym(xkb::Keycode::new(keycode)));
        match sym {
            ks::KEY_Page_Up => Some(true),
            ks::KEY_Page_Down => Some(false),
            _ => None,
        }
    }

    pub fn encode(&self, keycode: u32, cursor_keys_app: bool) -> Option<Vec<u8>> {
        let state = self.state.as_ref()?;
        let code = xkb::Keycode::new(keycode);
        let sym: u32 = u32::from(state.key_get_one_sym(code));

        let ctrl = self.mod_active("Control");
        let alt = self.mod_active("Mod1");
        let shift = self.mod_active("Shift");
        let logo = self.mod_active("Mod4");

        let prefix_alt = |bytes: &[u8]| -> Vec<u8> {
            if alt {
                let mut v = Vec::with_capacity(bytes.len() + 1);
                v.push(0x1b);
                v.extend_from_slice(bytes);
                v
            } else {
                bytes.to_vec()
            }
        };

        let modifier = 1 + (shift as u8) + (alt as u8) * 2 + (ctrl as u8) * 4;

        let cursor_seq = |final_byte: u8| -> Vec<u8> {
            if modifier > 1 {
                prefix_alt(format!("\x1b[1;{}{}", modifier, final_byte as char).as_bytes())
            } else if cursor_keys_app {
                prefix_alt(&[0x1b, b'O', final_byte])
            } else {
                prefix_alt(&[0x1b, b'[', final_byte])
            }
        };

        let tilde_seq = |num: u8| -> Vec<u8> {
            if modifier > 1 {
                prefix_alt(format!("\x1b[{};{}~", num, modifier).as_bytes())
            } else {
                prefix_alt(format!("\x1b[{}~", num).as_bytes())
            }
        };

        let bytes: Option<Vec<u8>> = match sym {
            ks::KEY_Return | ks::KEY_KP_Enter => Some(prefix_alt(b"\r")),
            ks::KEY_BackSpace => Some(prefix_alt(b"\x7f")),
            ks::KEY_Tab => {
                if shift {
                    Some(prefix_alt(b"\x1b[Z"))
                } else {
                    Some(prefix_alt(b"\t"))
                }
            }
            ks::KEY_ISO_Left_Tab => Some(prefix_alt(b"\x1b[Z")),
            ks::KEY_Escape => Some(b"\x1b".to_vec()),
            ks::KEY_Up => Some(cursor_seq(b'A')),
            ks::KEY_Down => Some(cursor_seq(b'B')),
            ks::KEY_Right => Some(cursor_seq(b'C')),
            ks::KEY_Left => Some(cursor_seq(b'D')),
            ks::KEY_Home => Some(cursor_seq(b'H')),
            ks::KEY_End => Some(cursor_seq(b'F')),
            ks::KEY_Insert => Some(tilde_seq(2)),
            ks::KEY_Delete => Some(tilde_seq(3)),
            ks::KEY_Page_Up => Some(tilde_seq(5)),
            ks::KEY_Page_Down => Some(tilde_seq(6)),
            ks::KEY_F1..=ks::KEY_F4 => {
                let final_byte = b'P' + (sym - ks::KEY_F1) as u8;
                if modifier > 1 {
                    Some(prefix_alt(
                        format!("\x1b[1;{}{}", modifier, final_byte as char).as_bytes(),
                    ))
                } else {
                    Some(vec![0x1b, b'O', final_byte])
                }
            }
            ks::KEY_F5 => Some(tilde_seq(15)),
            ks::KEY_F6 => Some(tilde_seq(17)),
            ks::KEY_F7 => Some(tilde_seq(18)),
            ks::KEY_F8 => Some(tilde_seq(19)),
            ks::KEY_F9 => Some(tilde_seq(20)),
            ks::KEY_F10 => Some(tilde_seq(21)),
            ks::KEY_F11 => Some(tilde_seq(23)),
            ks::KEY_F12 => Some(tilde_seq(24)),
            _ => {
                if logo {
                    None
                } else {
                    let mut text = state.key_get_utf8(code);
                    if ctrl && text.len() == 1 {
                        let b = text.as_bytes()[0];
                        if b.is_ascii() {
                            let lowered = b.to_ascii_lowercase();
                            let c = match lowered {
                                b'@' | b' ' | b'2' => Some(0u8),
                                b'a'..=b'z' => Some(lowered - b'a' + 1),
                                b'[' | b'3' => Some(0x1b),
                                b'\\' | b'4' => Some(0x1c),
                                b']' | b'5' => Some(0x1d),
                                b'^' | b'6' => Some(0x1e),
                                b'_' | b'7' | b'/' => Some(0x1f),
                                b'?' => Some(0x7f),
                                _ => None,
                            };
                            if let Some(c) = c {
                                text = String::from(c as char);
                            }
                        }
                    }
                    if text.is_empty() {
                        None
                    } else {
                        Some(prefix_alt(text.as_bytes()))
                    }
                }
            }
        };
        bytes
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn kb_us() -> Keyboard {
        let ctx = xkb::Context::new(xkb::CONTEXT_NO_FLAGS);
        let keymap =
            xkb::Keymap::new_from_names(&ctx, "", "", "us", "", None, xkb::KEYMAP_COMPILE_NO_FLAGS)
                .expect("us keymap");
        Keyboard {
            ctx,
            state: Some(xkb::State::new(&keymap)),
        }
    }

    #[test]
    fn encodes_text_and_modifiers() {
        let mut kb = kb_us();
        // xkb keycode 38 = evdev KEY_A + 8
        assert_eq!(kb.encode(38, false), Some(b"a".to_vec()));
        kb.set_mask(1, 0, 0, 0); // shift
        assert_eq!(kb.encode(38, false), Some(b"A".to_vec()));
        kb.set_mask(4, 0, 0, 0); // ctrl
        assert_eq!(kb.encode(38, false), Some(vec![1]));
        kb.set_mask(8, 0, 0, 0); // alt
        assert_eq!(kb.encode(38, false), Some(vec![0x1b, b'a']));
        kb.set_mask(0, 0, 0, 0);
        assert_eq!(kb.encode(36, false), Some(b"\r".to_vec())); // Return
        assert_eq!(kb.encode(22, false), Some(b"\x7f".to_vec())); // BackSpace
        assert_eq!(kb.encode(111, false), Some(b"\x1b[A".to_vec())); // Up
        assert_eq!(kb.encode(111, true), Some(b"\x1bOA".to_vec())); // Up in app mode
    }
}
