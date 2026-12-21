//! User-facing messages (Brazilian Portuguese), kept in one place so a
//! translation only has to touch this file and the labels in `app.rs`.

use caxi_core::{AlphabetError, Hotkey, HotkeyError};

pub fn hotkey_error(e: &HotkeyError) -> String {
    match e {
        HotkeyError::Empty => "Informe uma combinação de teclas.".into(),
        HotkeyError::MissingKey => "Falta a tecla principal (por exemplo, a letra F).".into(),
        HotkeyError::MultipleKeys => {
            "Use apenas uma tecla principal, junto com Ctrl, Alt, Shift ou Win.".into()
        }
        HotkeyError::UnknownKey(k) => format!("Tecla desconhecida: \"{k}\"."),
        HotkeyError::NeedsModifier => {
            "Inclua Ctrl, Alt ou Win; uma tecla sozinha atrapalharia a digitação.".into()
        }
        HotkeyError::ShiftOnly => "Shift sozinho não basta; combine com Ctrl, Alt ou Win.".into(),
        HotkeyError::Reserved(h) => {
            format!("{h} é reservado pelo Windows. Escolha outra combinação.")
        }
    }
}

pub fn alphabet_error(e: &AlphabetError) -> String {
    match e {
        AlphabetError::Empty => "Digite pelo menos algumas letras.".into(),
        AlphabetError::TooShort { min } => format!("Use pelo menos {min} caracteres diferentes."),
        AlphabetError::TooLong { max } => format!("Use no máximo {max} caracteres."),
        AlphabetError::InvalidChar(c) => {
            format!("Caractere inválido: \"{c}\". Use apenas letras (A-Z) e números, sem espaços ou acentos.")
        }
        AlphabetError::Duplicate(c) => format!("A letra \"{c}\" aparece mais de uma vez."),
    }
}

pub fn hotkey_in_use(h: &Hotkey) -> String {
    format!("O atalho {h} já está sendo usado por outro programa. Escolha outra combinação.")
}

pub fn hotkey_failed(h: &Hotkey, reason: &str) -> String {
    format!("Não foi possível registrar o atalho {h}: {reason}")
}

pub const ALTGR_WARNING: &str =
    "Ctrl+Alt+letra equivale a AltGr+letra em teclados como o ABNT2 e pode \
    impedir a digitação de alguns caracteres. Se notar isso, escolha outra combinação.";

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn every_error_has_a_message() {
        for e in [
            HotkeyError::Empty,
            HotkeyError::MissingKey,
            HotkeyError::MultipleKeys,
            HotkeyError::UnknownKey("x".into()),
            HotkeyError::NeedsModifier,
            HotkeyError::ShiftOnly,
            HotkeyError::Reserved("Alt+F4".into()),
        ] {
            assert!(!hotkey_error(&e).is_empty());
        }
        for e in [
            AlphabetError::Empty,
            AlphabetError::TooShort { min: 4 },
            AlphabetError::TooLong { max: 36 },
            AlphabetError::InvalidChar('ç'),
            AlphabetError::Duplicate('a'),
        ] {
            assert!(!alphabet_error(&e).is_empty());
        }
    }
}
