//! The same translation files the screens use.

use caliper_core::settings::Language;
use caliper_protocol::product::NAME;

pub fn word(language: Language, key: &str) -> String {
    let file = match language {
        Language::Fa => include_str!("../../../ui/src/i18n/fa.json"),
        Language::En => include_str!("../../../ui/src/i18n/en.json"),
    };
    let words: serde_json::Value = serde_json::from_str(file).unwrap_or_default();
    words[key].as_str().unwrap_or(key).replace("{app}", NAME)
}

/// Digits as the language writes them.
pub fn digits(language: Language, text: &str) -> String {
    match language {
        Language::En => text.into(),
        Language::Fa => text
            .chars()
            .map(|c| c.to_digit(10).and_then(|d| char::from_u32(0x6f0 + d)).unwrap_or(c))
            .collect(),
    }
}
