//! The detail screen's view data as the records of the surface.

use ehviewer_domain::contracts::{GalleryTag, GalleryTagPower, GalleryTagVote};
use ehviewer_domain::download::DownloadState;
use ehviewer_i18n::{Arg, Catalog, Plural, Str};
use ehviewer_screen_rules::gallery_transfers::suitable_title;
use ehviewer_screens::gallery_detail::{
    Body, CommentsFooter, Content, Detail, GalleryDetailModel, LoadState, Loaded,
};

use std::sync::Arc;

use super::super::access::text;
use super::super::appearance::CategoryColor;
use super::super::comments::{CommentCard, cards};
use super::super::gallery_list::actions_snapshot;
use super::super::images::{PreviewKey, ThumbnailKey};
use super::dialogs::{dialog, info_rows, notice, rating_text};
use super::records::{
    CommentsPreview, DetailBody, DetailContent, DetailLabels, DetailPage, DetailSnapshot,
    DetailState, DetailTag, DetailTagGroup, InfoCard, PreviewCell, PreviewState,
};
use ehviewer_data::clock::Clock;

pub(super) fn download_text(
    catalog: Catalog,
    state: Option<DownloadState>,
    outdated: bool,
) -> String {
    if outdated {
        return text(catalog, Str::DownloadUpdate);
    }
    text(
        catalog,
        match state {
            None | Some(DownloadState::Invalid) => Str::Download,
            Some(DownloadState::None) => Str::DownloadStateNone,
            Some(DownloadState::Waiting) => Str::DownloadStateWait,
            Some(DownloadState::Downloading) => Str::DownloadStateDownloading,
            Some(DownloadState::Finished) => Str::DownloadStateDownloaded,
            Some(DownloadState::Failed) => Str::DownloadStateFailed,
        },
    )
}

fn tags(model: &GalleryDetailModel, loaded: &Loaded) -> Vec<DetailTagGroup> {
    let votes = model.shows_vote_status();
    loaded
        .tags
        .iter()
        .map(|group| {
            let translations: Vec<Option<(String, String)>> = group
                .tags
                .iter()
                .map(|tag| model.translate_tag(&format!("{}:{}", group.namespace, tag.text)))
                .collect();
            DetailTagGroup {
                namespace: translations.iter().flatten().next().map_or_else(
                    || group.namespace.clone(),
                    |(namespace, _)| namespace.clone(),
                ),
                tags: group
                    .tags
                    .iter()
                    .zip(&translations)
                    .map(|(tag, translation)| {
                        detail_tag(&group.namespace, tag, translation.as_ref(), votes)
                    })
                    .collect(),
            }
        })
        .collect()
}

/// The chip of `tag` of `namespace`, with its translation when there is
/// one; while `votes` show, a solid tag is underlined and a voted one marked.
pub(super) fn detail_tag(
    namespace: &str,
    tag: &GalleryTag,
    translation: Option<&(String, String)>,
    votes: bool,
) -> DetailTag {
    let vote = match tag.vote {
        GalleryTagVote::None => None,
        GalleryTagVote::Up => Some("+1"),
        GalleryTagVote::Down => Some("-1"),
    };
    DetailTag {
        value: format!("{namespace}:{}", tag.text),
        text: translation.map_or_else(|| tag.text.clone(), |(_, text)| text.clone()),
        weak: tag.power == GalleryTagPower::Weak,
        solid: votes && tag.power == GalleryTagPower::Solid,
        vote: vote.filter(|_| votes).map(str::to_owned),
    }
}

fn page(
    catalog: Catalog,
    clock: Option<&Arc<dyn Clock>>,
    model: &GalleryDetailModel,
    loaded: &Loaded,
) -> DetailPage {
    let favorited = loaded.favorite.slot != -2;
    DetailPage {
        newer_versions: loaded
            .newer_versions
            .iter()
            .map(|version| {
                catalog
                    .format(
                        Str::NewerVersionTitle,
                        &[Arg::Text(&version.title), Arg::Text(&version.posted)],
                    )
                    .unwrap_or_default()
            })
            .collect(),
        newer_text: text(catalog, Str::NewerVersionAvailable),
        favorited,
        favorite_text: if favorited {
            loaded
                .favorite
                .name
                .clone()
                .unwrap_or_else(|| text(catalog, Str::LocalFavorites))
        } else {
            text(catalog, Str::NotFavorited)
        },
        similar_text: text(catalog, Str::SimilarGallery),
        archive_text: text(catalog, Str::Archive),
        torrent_text: catalog
            .format(Str::TorrentCount, &[Arg::Int(i64::from(loaded.torrents))])
            .unwrap_or_default(),
        rating: loaded.rating.value,
        rating_text: rating_text(catalog, loaded.rating.value, loaded.rating.count),
        tags: tags(model, loaded),
        no_tags_text: text(catalog, Str::NoTags),
        comments: loaded.comments.as_ref().map(|preview| CommentsPreview {
            comments: cards(catalog, clock, &preview.comments)
                .into_iter()
                .map(|card| CommentCard {
                    score: String::new(),
                    edited: String::new(),
                    ..card
                })
                .collect(),
            footer: text(
                catalog,
                match preview.footer {
                    CommentsFooter::NoComments => Str::NoComments,
                    CommentsFooter::NoMoreComments => Str::NoMoreComments,
                    CommentsFooter::MoreComments => Str::MoreComment,
                },
            ),
        }),
        previews: loaded
            .previews
            .iter()
            .map(|item| PreviewCell {
                position: item.position,
                image: item.thumbnail.as_ref().map(PreviewKey::of),
            })
            .collect(),
        previews_state: match &loaded.previews_state {
            LoadState::Idle => PreviewState::Idle,
            LoadState::Loading => PreviewState::Loading,
            LoadState::Failed(failure) => PreviewState::Failed {
                message: failure.text(catalog),
            },
        },
    }
}

fn content(
    catalog: Catalog,
    clock: Option<&Arc<dyn Clock>>,
    model: &GalleryDetailModel,
    content: &Content,
) -> DetailContent {
    let gallery = &content.gallery;
    let info = model.detail().map(|detail| InfoCard {
        language: detail.language.clone().unwrap_or_default(),
        size: detail.size.clone().unwrap_or_default(),
        favored: catalog
            .format(
                Str::FavoredTimes,
                &[Arg::Int(i64::from(detail.favorite_count))],
            )
            .unwrap_or_default(),
        pages: catalog
            .plural(
                Plural::PageCount,
                u64::try_from(gallery.page_count).unwrap_or(0),
                &[Arg::Int(i64::from(gallery.page_count))],
            )
            .unwrap_or_default(),
        posted: gallery.posted.clone(),
    });
    DetailContent {
        gid: gallery.gallery_id,
        cover: ThumbnailKey {
            key: gallery.thumbnail_key.clone(),
            gid: gallery.gallery_id,
        },
        category: CategoryColor::of(gallery.category),
        uploader: gallery.uploader.clone().unwrap_or_default(),
        read_text: if content.read_page == 0 {
            text(catalog, Str::Read)
        } else {
            catalog
                .format(Str::ReadFrom, &[Arg::Int(i64::from(content.read_page) + 1)])
                .unwrap_or_default()
        },
        download_text: download_text(catalog, content.download, model.download_outdated()),
        info,
        preview_columns: model.preview_columns(),
        state: match &content.detail {
            Detail::Loading => DetailState::Loading,
            Detail::Failed(failure) => DetailState::Failed {
                message: failure.text(catalog),
            },
            Detail::Loaded(loaded) => DetailState::Loaded {
                page: page(catalog, clock, model, loaded),
            },
        },
    }
}

/// The snapshot of `model` in the texts of `catalog`.
pub(super) fn snapshot(
    model: &GalleryDetailModel,
    catalog: Catalog,
    clock: Option<&Arc<dyn Clock>>,
) -> DetailSnapshot {
    let view = model.view();
    let (title, cover, slot, body) = match &view.body {
        Body::Loading => (String::new(), String::new(), -2, DetailBody::Loading),
        Body::Failed(failure) => (
            String::new(),
            String::new(),
            -2,
            DetailBody::Failed {
                message: failure.text(catalog),
            },
        ),
        Body::Content(shown) => (
            suitable_title(
                model.japanese_title(),
                &shown.gallery.title,
                shown.gallery.title_japanese.as_deref(),
            ),
            shown.cover.url.clone(),
            shown.gallery.favorite_slot,
            DetailBody::Content {
                content: content(catalog, clock, model, shown),
            },
        ),
    };
    let (dialog, read_offer) = view.dialog.as_ref().map_or((None, None), |asked| {
        dialog(catalog, slot, || info_rows(catalog, model, &cover), asked)
    });
    DetailSnapshot {
        title,
        labels: DetailLabels {
            share: text(catalog, Str::ActionShare),
            add_tag: text(catalog, Str::ActionAddTag),
            refresh: text(catalog, Str::Refresh),
            clear_cache: text(catalog, Str::ClearImageCache),
            open_in_browser: text(catalog, Str::OpenInOtherApp),
            export_archive: text(catalog, Str::ExportAsArchive),
        },
        body,
        dialog,
        read_offer,
        notice: view.notice.as_ref().map(|shown| notice(catalog, shown)),
        actions: actions_snapshot(catalog, &view.actions),
        web_url: model.url().to_owned(),
    }
}
