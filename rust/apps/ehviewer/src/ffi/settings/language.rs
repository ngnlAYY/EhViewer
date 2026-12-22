//! The names of the application's languages.

use ehviewer_domain::settings::language::SYSTEM;
use ehviewer_i18n::{Catalog, Str};

use crate::ffi::access::text;

/// The name of the language `tag` in that language; the device's language
/// is named in the catalog's.
pub(super) fn name(catalog: Catalog, tag: &str) -> String {
    match tag {
        SYSTEM => text(catalog, Str::AppLanguageSystem),
        "en" | "en-US" => "English".to_owned(),
        "de" => "Deutsch".to_owned(),
        "es" => "Español".to_owned(),
        "fr" => "Français".to_owned(),
        "ja" => "日本語".to_owned(),
        "ko" => "한국어".to_owned(),
        "nb-NO" => "Norsk bokmål (Norge)".to_owned(),
        "th" => "ไทย".to_owned(),
        "tr" => "Türkçe".to_owned(),
        "zh-CN" => "中文（中国）".to_owned(),
        "zh-HK" => "中文（中國香港特別行政區）".to_owned(),
        "zh-TW" => "中文（台灣）".to_owned(),
        other => other.to_owned(),
    }
}
