//! The locales the catalog ships and the choice of one from a locale list.

use ehviewer_domain::settings::language;

use crate::plural::Rule;

/// A resource directory of the catalog.
#[derive(Clone, Copy, Debug, Eq, Hash, PartialEq)]
pub enum Locale {
    /// The unqualified resources: English.
    Base,
    /// German.
    De,
    /// Spanish.
    Es,
    /// French.
    Fr,
    /// Japanese.
    Ja,
    /// Korean.
    Ko,
    /// Norwegian Bokmål (`nb-rNO`).
    NbNo,
    /// Thai.
    Th,
    /// Turkish.
    Tr,
    /// Simplified Chinese, China (`zh-rCN`).
    ZhCn,
    /// Traditional Chinese, Hong Kong (`zh-rHK`).
    ZhHk,
    /// Traditional Chinese, Taiwan (`zh-rTW`).
    ZhTw,
}

/// A parsed language tag: lowercase language, script and region as written.
struct Tag {
    language: String,
    script: Option<String>,
    region: Option<String>,
}

fn parse(tag: &str) -> Option<Tag> {
    let mut parts = tag.split(['-', '_']);
    let language = parts.next()?.to_ascii_lowercase();
    if !(2..=3).contains(&language.len()) || !language.bytes().all(|b| b.is_ascii_lowercase()) {
        return None;
    }
    let (mut script, mut region) = (None, None);
    for part in parts.take_while(|part| part.len() != 1) {
        let alphabetic = part.bytes().all(|b| b.is_ascii_alphabetic());
        if part.len() == 4 && alphabetic && script.is_none() && region.is_none() {
            script = Some(part.to_ascii_lowercase());
        } else if region.is_none()
            && ((part.len() == 2 && alphabetic)
                || (part.len() == 3 && part.bytes().all(|b| b.is_ascii_digit())))
        {
            region = Some(part.to_ascii_uppercase());
        }
    }
    Some(Tag {
        language,
        script,
        region,
    })
}

impl Locale {
    /// Every locale, the base first.
    pub const ALL: [Self; 12] = [
        Self::Base,
        Self::De,
        Self::Es,
        Self::Fr,
        Self::Ja,
        Self::Ko,
        Self::NbNo,
        Self::Th,
        Self::Tr,
        Self::ZhCn,
        Self::ZhHk,
        Self::ZhTw,
    ];

    /// The resource directory's name.
    #[must_use]
    pub const fn directory(self) -> &'static str {
        match self {
            Self::Base => "base",
            Self::De => "de",
            Self::Es => "es",
            Self::Fr => "fr",
            Self::Ja => "ja",
            Self::Ko => "ko",
            Self::NbNo => "nb-rNO",
            Self::Th => "th",
            Self::Tr => "tr",
            Self::ZhCn => "zh-rCN",
            Self::ZhHk => "zh-rHK",
            Self::ZhTw => "zh-rTW",
        }
    }

    /// The language tag the application's locale configuration lists for the
    /// locale: the base is `en-US`, a qualified directory its language and
    /// region.
    #[must_use]
    pub const fn tag(self) -> &'static str {
        match self {
            Self::Base => "en-US",
            Self::NbNo => "nb-NO",
            Self::ZhCn => "zh-CN",
            Self::ZhHk => "zh-HK",
            Self::ZhTw => "zh-TW",
            other => other.directory(),
        }
    }

    /// The locale one language tag selects; `None` when no shipped locale has
    /// the tag's language or the tag is malformed.
    ///
    /// The language decides: `en` selects the base, `nb` and `no` Norwegian
    /// Bokmål. Chinese goes by script, else by region: Hant and the regions TW,
    /// HK and MO are traditional (HK and MO select Hong Kong, the rest Taiwan);
    /// every other Chinese tag is simplified. Other regions, variants and
    /// extensions do not matter.
    #[must_use]
    pub fn from_tag(tag: &str) -> Option<Self> {
        let tag = parse(tag)?;
        Some(match tag.language.as_str() {
            "en" => Self::Base,
            "de" => Self::De,
            "es" => Self::Es,
            "fr" => Self::Fr,
            "ja" => Self::Ja,
            "ko" => Self::Ko,
            "nb" | "no" => Self::NbNo,
            "th" => Self::Th,
            "tr" => Self::Tr,
            "zh" => {
                let region = tag.region.as_deref();
                let traditional = match tag.script.as_deref() {
                    Some(script) => script == "hant",
                    None => matches!(region, Some("TW" | "HK" | "MO")),
                };
                match (traditional, region) {
                    (false, _) => Self::ZhCn,
                    (true, Some("HK" | "MO")) => Self::ZhHk,
                    (true, _) => Self::ZhTw,
                }
            }
            _ => return None,
        })
    }

    /// The locale for an ordered locale list: the first tag a shipped locale
    /// serves, else the base.
    #[must_use]
    pub fn resolve<S: AsRef<str>>(tags: &[S]) -> Self {
        tags.iter()
            .find_map(|tag| Self::from_tag(tag.as_ref()))
            .unwrap_or(Self::Base)
    }

    /// The locale for the application language setting: a tag the setting
    /// names, else the device's locale list.
    #[must_use]
    pub fn for_setting<S: AsRef<str>>(setting: &str, device: &[S]) -> Self {
        match language::locale_tag(setting) {
            Some(tag) => Self::from_tag(tag).unwrap_or(Self::Base),
            None => Self::resolve(device),
        }
    }

    /// The locales that supply a string this locale lacks, in order, ending
    /// with the base. The two traditional Chinese locales fill in for each
    /// other, because they match the same requests.
    #[must_use]
    pub const fn chain(self) -> &'static [Self] {
        match self {
            Self::Base => &[Self::Base],
            Self::De => &[Self::De, Self::Base],
            Self::Es => &[Self::Es, Self::Base],
            Self::Fr => &[Self::Fr, Self::Base],
            Self::Ja => &[Self::Ja, Self::Base],
            Self::Ko => &[Self::Ko, Self::Base],
            Self::NbNo => &[Self::NbNo, Self::Base],
            Self::Th => &[Self::Th, Self::Base],
            Self::Tr => &[Self::Tr, Self::Base],
            Self::ZhCn => &[Self::ZhCn, Self::Base],
            Self::ZhHk => &[Self::ZhHk, Self::ZhTw, Self::Base],
            Self::ZhTw => &[Self::ZhTw, Self::ZhHk, Self::Base],
        }
    }

    /// The plural rule of the locale's language.
    #[must_use]
    pub const fn plural_rule(self) -> Rule {
        match self {
            Self::Base | Self::De | Self::NbNo | Self::Tr => Rule::One,
            Self::Es => Rule::Spanish,
            Self::Fr => Rule::French,
            Self::Ja | Self::Ko | Self::Th | Self::ZhCn | Self::ZhHk | Self::ZhTw => Rule::Other,
        }
    }

    /// The decimal separator of the locale's language.
    #[must_use]
    pub const fn decimal_separator(self) -> char {
        match self {
            Self::De | Self::Es | Self::Fr | Self::NbNo | Self::Tr => ',',
            _ => '.',
        }
    }
}

#[cfg(test)]
mod tests;
