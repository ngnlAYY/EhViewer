//! The texts of the settings rows, dialogs and messages in a locale.

use ehviewer_i18n::{Arg, Catalog, Str};
use ehviewer_screen_rules::eh_settings::FavSlotSummary;
use ehviewer_screens::settings::{Choice, Id, Kind, Label, Row, Summary};

use super::language;
use super::records::{
    ChoiceEntry, LanguageEntry, RowControl, SettingsRow, StyleSpan, StyledText, TextStyle,
};
use crate::ffi::access::text as plain;

/// The text of `key` with `args`; the template itself when an argument does
/// not fit.
pub(super) fn format(catalog: Catalog, key: Str, args: &[Arg<'_>]) -> String {
    catalog
        .format(key, args)
        .unwrap_or_else(|_| catalog.text(key).to_owned())
}

/// The key of a row's title.
pub(super) const fn title_key(id: Id) -> Str {
    match id {
        Id::Eh => Str::SettingsEh,
        Id::Download => Str::SettingsDownload,
        Id::Privacy => Str::SettingsPrivacy,
        Id::Advanced => Str::SettingsAdvanced,
        Id::About => Str::SettingsAbout,
        Id::Account => Str::AccountName,
        Id::GallerySite => Str::SettingsEhGallerySite,
        Id::UserConfig => Str::SettingsUConfig,
        Id::MyTags => Str::SettingsMyTags,
        Id::DefaultFavoriteSlot => Str::DefaultFavoritesCollection,
        Id::DarkTheme => Str::DarkTheme,
        Id::BlackDarkTheme => Str::BlackDarkTheme,
        Id::HarmonizeCategoryColor => Str::HarmonizeCategoryColor,
        Id::LaunchPage => Str::SettingsEhLaunchPage,
        Id::ListMode => Str::SettingsEhListMode,
        Id::ListThumbSize => Str::ListTileThumbSize,
        Id::DetailSize => Str::SettingsEhDetailSize,
        Id::ThumbColumns => Str::SettingsEhThumbColumns,
        Id::ShowGalleryPages => Str::SettingsEhShowGalleryPages,
        Id::ShowReadingProgress => Str::SettingsEhShowReadingProgress,
        Id::ShowVoteStatus => Str::SettingsEhShowVoteStatus,
        Id::ShowComments => Str::SettingsEhShowGalleryComments,
        Id::CommentThreshold => Str::SettingsEhShowGalleryCommentThreshold,
        Id::ShowTagTranslations => Str::SettingsEhShowTagTranslations,
        Id::TagTranslationsSource => Str::SettingsEhTagTranslationsSource,
        Id::Filter => Str::SettingsEhFilter,
        Id::MeteredNetworkWarning => Str::SettingsEhMeteredNetworkWarning,
        Id::ShowJpnTitle => Str::SettingsEhShowJpnTitle,
        Id::RequestNews => Str::SettingsEhRequestNews,
        Id::RequestNewsTime => Str::SettingsEhRequestNewsTimepicker,
        Id::HideHvEvents => Str::SettingsEhHideHvEvents,
        Id::Security => Str::SettingsPrivacyRequireUnlock,
        Id::SecurityDelay => Str::SettingsPrivacyRequireUnlockDelay,
        Id::EnabledSecurity => Str::SettingsPrivacySecure,
        Id::ClearSearchHistory => Str::ClearSearchHistory,
        Id::SaveParseErrorBody => Str::SettingsAdvancedSaveParseErrorBody,
        Id::SaveCrashLog => Str::SettingsAdvancedSaveCrashLog,
        Id::DumpLog => Str::SettingsAdvancedDumpLogcat,
        Id::ReadCacheSize => Str::SettingsAdvancedReadCacheSize,
        Id::AppLanguage => Str::SettingsAdvancedAppLanguageTitle,
        Id::HardwareBitmapThreshold => Str::SettingsAdvancedHardwareBitmapThreshold,
        Id::PreloadThumbAggressively => Str::PreloadThumbAggressively,
        Id::AnimateItems => Str::AnimateItems,
        Id::DesktopSite => Str::DesktopSite,
        Id::ExportData => Str::SettingsAdvancedExportData,
        Id::ImportData => Str::SettingsAdvancedImportData,
        Id::BackupFavorites => Str::SettingsAdvancedBackupFavorite,
        Id::OpenByDefault => Str::OpenByDefault,
        Id::DownloadLocation => Str::SettingsDownloadDownloadLocation,
        Id::MediaScan => Str::SettingsDownloadMediaScan,
        Id::MultiThreadDownload => Str::SettingsDownloadConcurrency,
        Id::DownloadDelay => Str::SettingsDownloadDownloadDelay,
        Id::TimeoutSpeed => Str::SettingsDownloadTimeoutSpeed,
        Id::PreloadImage => Str::SettingsDownloadPreloadImage,
        Id::DownloadOriginImage => Str::SettingsDownloadDownloadOriginImage,
        Id::SaveAsCbz => Str::SettingsDownloadSaveAsCbz,
        Id::ArchiveMetadata => Str::SettingsDownloadArchiveMetadata,
        Id::Declaration => Str::SettingsAboutDeclaration,
        Id::Author => Str::SettingsAboutAuthor,
        Id::LatestRelease => Str::SettingsAboutLatestRelease,
        Id::Source => Str::SettingsAboutSource,
        Id::License => Str::License,
        Id::Version => Str::SettingsAboutVersion,
        Id::BackupBeforeUpdate => Str::BackupBeforeUpdate,
        Id::CiUpdateChannel => Str::UseCiUpdateChannel,
        Id::AutoUpdates => Str::AutoUpdates,
        Id::CheckForUpdates => Str::SettingsAboutCheckForUpdates,
    }
}

/// The key of the text a row shows when its summary is fixed.
const fn fixed_key(id: Id) -> Option<Str> {
    match id {
        Id::UserConfig => Some(Str::SettingsUConfigSummary),
        Id::MyTags => Some(Str::SettingsMyTagsSummary),
        Id::ShowGalleryPages => Some(Str::SettingsEhShowGalleryPagesSummary),
        Id::ShowReadingProgress => Some(Str::SettingsEhShowReadingProgressSummary),
        Id::ShowComments => Some(Str::SettingsEhShowGalleryCommentsSummary),
        Id::CommentThreshold => Some(Str::SettingsEhShowGalleryCommentThresholdSummary),
        Id::ShowTagTranslations => Some(Str::SettingsEhShowTagTranslationsSummary),
        Id::Filter => Some(Str::SettingsEhFilterSummary),
        Id::ShowJpnTitle => Some(Str::SettingsEhShowJpnTitleSummary),
        Id::EnabledSecurity => Some(Str::SettingsPrivacySecureSummary),
        Id::ClearSearchHistory => Some(Str::ClearSearchHistorySummary),
        Id::SaveParseErrorBody => Some(Str::SettingsAdvancedSaveParseErrorBodySummary),
        Id::SaveCrashLog => Some(Str::SettingsAdvancedSaveCrashLogSummary),
        Id::DumpLog => Some(Str::SettingsAdvancedDumpLogcatSummary),
        Id::HardwareBitmapThreshold => Some(Str::SettingsAdvancedHardwareBitmapThresholdSummary),
        Id::AnimateItems => Some(Str::AnimateItemsSummary),
        Id::DesktopSite => Some(Str::DesktopSiteSummary),
        Id::ExportData => Some(Str::SettingsAdvancedExportDataSummary),
        Id::ImportData => Some(Str::SettingsAdvancedImportDataSummary),
        Id::BackupFavorites => Some(Str::SettingsAdvancedBackupFavoriteSummary),
        Id::DownloadOriginImage => Some(Str::SettingsDownloadDownloadOriginImageSummary),
        Id::ArchiveMetadata => Some(Str::SettingsDownloadArchiveMetadataSummary),
        Id::Declaration => Some(Str::SettingsAboutDeclarationSummary),
        Id::Author => Some(Str::SettingsAboutAuthorSummary),
        Id::TagTranslationsSource => Some(Str::SettingsEhTagTranslationsSourceUrl),
        _ => None,
    }
}

/// The key of a resource a choice names; the message of a missing one is
/// the name.
fn named(catalog: Catalog, name: &str) -> String {
    Str::ALL
        .iter()
        .find(|key| key.name() == name)
        .map_or_else(|| name.to_owned(), |key| plain(catalog, *key))
}

fn label(catalog: Catalog, label: &Label) -> String {
    match label {
        Label::Key(name) => named(catalog, name),
        Label::Number(number) => number.to_string(),
        Label::Megabytes(number) => format!("{number} MB"),
    }
}

/// Markup the catalog's texts carry as text: `<b>`, `<del>`, `<br>` and the
/// entities `&lt;`, `&gt;` and `&amp;`, with `$` standing for an `@` the
/// resource keeps from a mail address's scraping. An escaped pair
/// `&lt;...&gt;` is a tag no text keeps, as an HTML reader drops a tag it does
/// not know.
pub(super) fn styled(markup: &str) -> StyledText {
    let mut text = String::new();
    let mut spans = Vec::new();
    let mut open: Vec<(TextStyle, u32)> = Vec::new();
    let mut units = 0_u32;
    let mut rest = markup;
    let push = |text: &mut String, units: &mut u32, piece: &str| {
        text.push_str(piece);
        *units += u32::try_from(piece.encode_utf16().count()).unwrap_or(u32::MAX);
    };
    while let Some(first) = rest.chars().next() {
        let tag = [
            ("<br>", None),
            ("<b>", Some((TextStyle::Bold, true))),
            ("</b>", Some((TextStyle::Bold, false))),
            ("<del>", Some((TextStyle::Strike, true))),
            ("</del>", Some((TextStyle::Strike, false))),
        ]
        .into_iter()
        .find(|(name, _)| rest.starts_with(name));
        if let Some((name, style)) = tag {
            rest = &rest[name.len()..];
            match style {
                None => push(&mut text, &mut units, "\n"),
                Some((style, true)) => open.push((style, units)),
                Some((style, false)) => {
                    if let Some(index) = open.iter().rposition(|(open, _)| *open == style) {
                        let (style, start) = open.remove(index);
                        spans.push(StyleSpan {
                            style,
                            start,
                            end: units,
                        });
                    }
                }
            }
            continue;
        }
        if let Some(end) = rest
            .strip_prefix("&lt;")
            .and_then(|inner| inner.find("&gt;"))
        {
            rest = &rest["&lt;".len() + end + "&gt;".len()..];
            continue;
        }
        let entity = [("&lt;", "<"), ("&gt;", ">"), ("&amp;", "&")]
            .into_iter()
            .find(|(name, _)| rest.starts_with(name));
        if let Some((name, replacement)) = entity {
            rest = &rest[name.len()..];
            push(&mut text, &mut units, replacement);
        } else {
            rest = &rest[first.len_utf8()..];
            let shown = if first == '$' { '@' } else { first };
            push(&mut text, &mut units, shown.encode_utf8(&mut [0; 4]));
        }
    }
    StyledText { text, spans }
}

fn plain_text(text: String) -> StyledText {
    StyledText {
        text,
        spans: Vec::new(),
    }
}

fn number_key(id: Id) -> Option<Str> {
    match id {
        Id::SecurityDelay => Some(Str::SettingsPrivacyRequireUnlockDelaySummary),
        Id::MultiThreadDownload => Some(Str::SettingsDownloadConcurrencySummary),
        Id::DownloadDelay => Some(Str::SettingsDownloadDownloadDelaySummary),
        Id::PreloadImage => Some(Str::SettingsDownloadPreloadImageSummary),
        _ => None,
    }
}

fn summary(
    catalog: Catalog,
    row: &Row,
    favorites: &[String],
    selected: Option<String>,
) -> Option<StyledText> {
    match &row.summary {
        Summary::None => match &row.kind {
            Kind::Link(url) => url
                .clone()
                .or_else(|| fixed_key(row.id).map(|key| plain(catalog, key)))
                .map(plain_text),
            _ => selected.map(plain_text),
        },
        Summary::Fixed => fixed_key(row.id).map(|key| {
            if row.id == Id::Author {
                styled(catalog.text(key))
            } else {
                plain_text(plain(catalog, key))
            }
        }),
        Summary::Text(text) => Some(plain_text(text.clone())),
        Summary::State(on) => Some(plain_text(plain(
            catalog,
            if *on {
                Str::SettingsDownloadMediaScanSummaryOn
            } else {
                Str::SettingsDownloadMediaScanSummaryOff
            },
        ))),
        Summary::Number(number) => number_key(row.id)
            .map(|key| plain_text(format(catalog, key, &[Arg::Int(i64::from(*number))]))),
        Summary::Immediately => Some(plain_text(plain(
            catalog,
            Str::SettingsPrivacyRequireUnlockDelaySummaryImmediately,
        ))),
        Summary::FavoriteSlot(slot) => Some(plain_text(match slot {
            FavSlotSummary::Local => plain(catalog, Str::LocalFavorites),
            FavSlotSummary::Slot(index) => usize::try_from(*index)
                .ok()
                .and_then(|index| favorites.get(index))
                .cloned()
                .unwrap_or_default(),
            FavSlotSummary::Warning => plain(catalog, Str::DefaultFavoritesWarning),
        })),
        Summary::Build(build) => Some(plain_text(format!(
            "{} ({})\n{}",
            build.version_name,
            build.commit_sha,
            format_time(catalog, &build.commit_time)
        ))),
    }
}

fn format_time(catalog: Catalog, time: &str) -> String {
    format(catalog, Str::SettingsAboutCommitTime, &[Arg::Text(time)])
}

fn control(catalog: Catalog, row: &Row) -> (RowControl, Option<String>) {
    match &row.kind {
        Kind::Page => (RowControl::Page, None),
        Kind::Action => (RowControl::Action, None),
        Kind::Info => (RowControl::Info, None),
        Kind::Link(url) => (
            RowControl::Link {
                url: url
                    .clone()
                    .or_else(|| fixed_key(row.id).map(|key| plain(catalog, key)))
                    .unwrap_or_default(),
            },
            None,
        ),
        Kind::Switch { checked } => (RowControl::Switch { checked: *checked }, None),
        Kind::Choice { choices, selected } => {
            let entries: Vec<ChoiceEntry> = choices
                .iter()
                .map(|Choice { value, label: text }| ChoiceEntry {
                    value: *value,
                    label: label(catalog, text),
                })
                .collect();
            let shown = entries
                .iter()
                .find(|entry| entry.value == *selected)
                .map(|entry| entry.label.clone());
            (
                RowControl::Choice {
                    entries,
                    selected: *selected,
                },
                shown,
            )
        }
        Kind::Slider {
            min,
            max,
            steps,
            value,
            shown,
            shown_positions,
        } => (
            RowControl::Slider {
                min: *min,
                max: *max,
                steps: *steps,
                value: *value,
                shown: *shown,
                shown_positions: shown_positions.clone(),
            },
            None,
        ),
        Kind::Language {
            languages,
            selected,
        } => {
            let entries: Vec<LanguageEntry> = languages
                .iter()
                .map(|tag| LanguageEntry {
                    tag: tag.clone(),
                    label: language::name(catalog, tag),
                })
                .collect();
            let shown = entries
                .iter()
                .find(|entry| entry.tag == *selected)
                .map(|entry| entry.label.clone());
            (
                RowControl::Language {
                    entries,
                    selected: selected.clone(),
                },
                shown,
            )
        }
    }
}

/// The record of a row in the locale of `catalog`; `favorites` are the
/// names of the cloud slots.
pub(super) fn row(catalog: Catalog, row: &Row, favorites: &[String]) -> SettingsRow {
    let (kind, selected) = control(catalog, row);
    SettingsRow {
        id: row.id.into(),
        title: plain(catalog, title_key(row.id)),
        summary: summary(catalog, row, favorites, selected),
        enabled: row.enabled,
        control: kind,
    }
}
