//! The dialogs and messages of the gallery detail screen as records.

use ehviewer_domain::display_rules::rating_bucket;
use ehviewer_domain::gallery_rules::category_name;
use ehviewer_i18n::{Arg, Catalog, Str};
use ehviewer_screens::gallery_actions::Sheet;
use ehviewer_screens::gallery_detail::{
    ArchiveLabel, ArchiveRow, CostLabel, Dialog, GalleryDetailModel, Notice,
};

use super::super::comments::plain;
use super::super::gallery_list::action_sheet;
use super::records::{
    ArchiveItem, DetailDialog, FundsItem, InfoAction, InfoRow, ReadOffer, TorrentRow,
};
use ehviewer_screens::env::Failure;

fn text(catalog: Catalog, key: Str) -> String {
    catalog.text(key).to_owned()
}

/// The text a rating of `halves` half stars shows.
fn rating_name(catalog: Catalog, stars: f32) -> String {
    let key = match rating_bucket(stars).ok().flatten() {
        Some(1) => Str::Rating1,
        Some(2) => Str::Rating2,
        Some(3) => Str::Rating3,
        Some(4) => Str::Rating4,
        Some(5) => Str::Rating5,
        Some(6) => Str::Rating6,
        Some(7) => Str::Rating7,
        Some(8) => Str::Rating8,
        Some(9) => Str::Rating9,
        Some(10) => Str::Rating10,
        _ => Str::RatingNone,
    };
    text(catalog, key)
}

/// The rating's text with its value and count.
pub(super) fn rating_text(catalog: Catalog, stars: f32, count: i32) -> String {
    catalog
        .format(
            Str::RatingText,
            &[
                Arg::Text(&rating_name(catalog, stars)),
                Arg::Float(f64::from(stars)),
                Arg::Int(i64::from(count)),
            ],
        )
        .unwrap_or_default()
}

/// `amount` with its digits in groups of three.
pub(super) fn grouped(amount: i64) -> String {
    let digits = amount.unsigned_abs().to_string();
    let mut out = String::new();
    for (index, digit) in digits.chars().enumerate() {
        if index > 0 && (digits.len() - index).is_multiple_of(3) {
            out.push(',');
        }
        out.push(digit);
    }
    if amount < 0 {
        out.insert(0, '-');
    }
    out
}

fn archive_item(catalog: Catalog, row: &ArchiveRow) -> ArchiveItem {
    ArchiveItem {
        source: u32::try_from(row.source).unwrap_or(u32::MAX),
        name: match &row.name {
            ArchiveLabel::Original => text(catalog, Str::ArchiveOriginal),
            ArchiveLabel::Resample => text(catalog, Str::ArchiveResample),
            ArchiveLabel::Server(name) => name.clone(),
        },
        cost: match &row.cost {
            CostLabel::Free => text(catalog, Str::ArchiveFree),
            CostLabel::Text(cost) => cost.clone(),
        },
        size: row.size.clone(),
    }
}

pub(super) fn info_rows(catalog: Catalog, model: &GalleryDetailModel, cover: &str) -> Vec<InfoRow> {
    let Some(detail) = model.detail() else {
        return Vec::new();
    };
    let info = &detail.gallery_info;
    let row = |key: Str, value: String, action: InfoAction| InfoRow {
        key: text(catalog, key),
        value,
        action,
    };
    let copy = |key: Str, value: String| row(key, value, InfoAction::Copy);
    vec![
        copy(Str::KeyGid, info.gallery_id.to_string()),
        copy(Str::KeyToken, info.token.clone()),
        row(Str::KeyUrl, model.url().to_owned(), InfoAction::CopyLink),
        copy(Str::KeyTitle, info.title.clone()),
        copy(
            Str::KeyTitleJpn,
            info.title_japanese.clone().unwrap_or_default(),
        ),
        copy(Str::KeyThumb, cover.to_owned()),
        copy(Str::KeyCategory, category_name(info.category).to_owned()),
        copy(Str::KeyUploader, info.uploader.clone().unwrap_or_default()),
        copy(Str::KeyPosted, info.posted.clone()),
        row(
            Str::KeyParent,
            detail.parent.clone().unwrap_or_default(),
            InfoAction::Open,
        ),
        copy(Str::KeyVisible, detail.visible.clone().unwrap_or_default()),
        copy(
            Str::KeyLanguage,
            detail.language.clone().unwrap_or_default(),
        ),
        copy(Str::KeyPages, info.page_count.to_string()),
        copy(Str::KeySize, detail.size.clone().unwrap_or_default()),
        copy(Str::KeyFavoriteCount, detail.favorite_count.to_string()),
        copy(Str::KeyFavorited, (info.favorite_slot > -1).to_string()),
        copy(Str::KeyRatingCount, detail.rating_count.to_string()),
        copy(Str::KeyRating, info.rating.to_string()),
        copy(Str::KeyTorrents, detail.torrent_count.to_string()),
        copy(Str::KeyTorrentUrl, model.torrent_url()),
        copy(
            Str::FavoriteName,
            info.favorite_name.clone().unwrap_or_default(),
        ),
    ]
}

#[allow(
    clippy::too_many_lines,
    reason = "one arm per dialog the model can ask, each a plain record"
)]
/// The dialog or the read offer `dialog` asks for.
pub(super) fn dialog(
    catalog: Catalog,
    favorite_slot: i32,
    info: impl FnOnce() -> Vec<InfoRow>,
    dialog: &Dialog,
) -> (Option<DetailDialog>, Option<ReadOffer>) {
    let asked = |dialog| (Some(dialog), None);
    let confirm = |key: Str, argument: &str| {
        catalog
            .format(key, &[Arg::Text(argument)])
            .unwrap_or_else(|_| argument.to_owned())
    };
    match dialog {
        Dialog::AddTags => asked(DetailDialog::AddTags {
            title: text(catalog, Str::ActionAddTag),
            hint: text(catalog, Str::ActionAddTagTip),
        }),
        Dialog::ConfirmClearCache => asked(DetailDialog::ConfirmClearCache {
            title: text(catalog, Str::ClearImageCache),
            message: text(catalog, Str::ClearImageCacheConfirm),
            confirm_text: text(catalog, Str::ClearAll),
        }),
        Dialog::DownloadFirst => asked(DetailDialog::DownloadFirst {
            message: text(catalog, Str::DownloadGalleryFirst),
        }),
        Dialog::ReadFrom { page } => (
            None,
            Some(ReadOffer {
                message: catalog
                    .format(Str::ReadFrom, &[Arg::Int(i64::from(*page))])
                    .unwrap_or_default(),
                action: text(catalog, Str::Read),
            }),
        ),
        Dialog::FilterUploader { uploader } => asked(DetailDialog::ConfirmBlock {
            message: confirm(Str::FilterTheUploader, uploader),
        }),
        Dialog::FilterTag { tag } => asked(DetailDialog::ConfirmBlock {
            message: confirm(
                Str::FilterTheTag,
                tag.split_once(':').map_or(tag.as_str(), |(_, text)| text),
            ),
        }),
        Dialog::Rating { initial } => asked(DetailDialog::Rating {
            title: text(catalog, Str::Rate),
            initial: *initial,
            texts: (0..=10_u8)
                .map(|halves| rating_name(catalog, f32::from(halves) / 2.0))
                .collect(),
        }),
        Dialog::Info => asked(DetailDialog::Info {
            title: text(catalog, Str::GalleryInfo),
            rows: info(),
        }),
        Dialog::ConfirmRemoveDownload {
            title,
            remove_files,
        } => asked(DetailDialog::Sheet {
            sheet: action_sheet(
                catalog,
                &Sheet::ConfirmRemove {
                    title: title.clone(),
                    remove_files: *remove_files,
                },
            ),
        }),
        Dialog::FavoriteSlot {
            names,
            remove_row,
            note,
        } => asked(DetailDialog::Sheet {
            sheet: action_sheet(
                catalog,
                &Sheet::FavoriteSlot {
                    names: names.clone(),
                    remove_row: *remove_row,
                    current: favorite_slot,
                    note: note.clone(),
                },
            ),
        }),
        Dialog::Torrents { torrents } => asked(DetailDialog::Torrents {
            title: text(catalog, Str::Torrents),
            rows: torrents
                .iter()
                .map(|torrent| TorrentRow {
                    name: torrent.name.clone(),
                    posted: torrent.posted.clone(),
                    uploader: torrent.uploader.clone(),
                    size: torrent.size.clone(),
                    stats: format!(
                        "\u{2191}{} \u{2193}{} \u{2713}{}",
                        torrent.seeds, torrent.peers, torrent.downloads
                    ),
                    outdated: torrent.outdated,
                })
                .collect(),
        }),
        Dialog::Archives {
            funds,
            regular,
            hath,
        } => asked(DetailDialog::Archives {
            funds_title: text(catalog, Str::CurrentFunds),
            funds: funds
                .iter()
                .flat_map(|funds| {
                    [
                        FundsItem {
                            kind: "GP".to_owned(),
                            amount: format!("{}k", grouped(i64::from(funds.gp))),
                        },
                        FundsItem {
                            kind: "C".to_owned(),
                            amount: grouped(i64::from(funds.credit)),
                        },
                    ]
                })
                .collect(),
            regular: regular
                .iter()
                .map(|row| archive_item(catalog, row))
                .collect(),
            hath: hath.iter().map(|row| archive_item(catalog, row)).collect(),
        }),
    }
}

fn failed(failure: &Failure) -> String {
    failure.message().to_owned()
}

/// The text of a notice.
pub(super) fn notice(catalog: Catalog, notice: &Notice) -> String {
    let key = match notice {
        Notice::Event(html) => return plain(html),
        Notice::VoteFailed(failure)
        | Notice::DownloadFailed(failure)
        | Notice::RemoveFailed(failure)
        | Notice::TransferFailed(failure) => return failed(failure),
        Notice::SignInFirst => Str::SignInFirst,
        Notice::TagsVoted => Str::TagVoteSuccessfully,
        Notice::CacheCleared => Str::ImageCacheCleared,
        Notice::Exported => Str::ExportAsArchiveSuccess,
        Notice::ExportFailed => Str::ExportAsArchiveFailed,
        Notice::FilterAdded => Str::FilterAdded,
        Notice::Rated => Str::RateSuccessfully,
        Notice::RateFailed => Str::RateFailed,
        Notice::NoTorrents => Str::NoTorrents,
        Notice::NoArchives => Str::NoArchives,
        Notice::ArchiveStarted => Str::DownloadArchiveStarted,
        Notice::ArchiveDownloadFailed => Str::DownloadArchiveFailure,
        Notice::Favorited => Str::AddToFavoriteSuccess,
        Notice::FavoriteFailed => Str::AddToFavoriteFailure,
        Notice::Unfavorited => Str::RemoveFromFavoriteSuccess,
        Notice::UnfavoriteFailed => Str::RemoveFromFavoriteFailure,
    };
    text(catalog, key)
}
