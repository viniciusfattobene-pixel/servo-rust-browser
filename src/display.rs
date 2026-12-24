/* This Source Code Form is subject to the terms of the Mozilla Public
 * License, v. 2.0. If a copy of the MPL was not distributed with this
 * file, You can obtain one at https://mozilla.org/MPL/2.0/. */

pub(super) fn unsafe_display_char(ch: char) -> bool {
    ch.is_control()
        || matches!(
            ch,
            '\u{061c}' | '\u{200e}' | '\u{200f}' | '\u{202a}'..='\u{202e}' | '\u{2066}'..='\u{2069}'
        )
}

pub(super) fn valid_profile_name(name: &str) -> bool {
    !name.is_empty()
        && name == name.trim()
        && name.chars().count() <= 80
        && !name.chars().any(unsafe_display_char)
}

pub(super) fn safe_display_text(text: &str, max_chars: usize) -> String {
    text.chars()
        .filter(|ch| !unsafe_display_char(*ch))
        .take(max_chars)
        .collect()
}

pub(super) fn safe_page_title(title: &str) -> String {
    safe_display_text(title, 120)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn removes_controls_and_bidi_overrides_from_page_titles() {
        assert_eq!(safe_page_title("Banco\n\u{202e}site"), "Bancosite");
        assert_eq!(safe_page_title(&"x".repeat(200)).chars().count(), 120);
    }

    #[test]
    fn limits_bookmark_text_without_bidi_controls() {
        assert_eq!(safe_display_text("A\u{202e}B\nC", 3), "ABC");
    }

    #[test]
    fn rejects_profile_names_that_can_control_window_text() {
        assert!(!valid_profile_name("Teste\nOutro"));
        assert!(!valid_profile_name("Banco\u{202e}"));
        assert!(valid_profile_name("Vinicius"));
    }
}
