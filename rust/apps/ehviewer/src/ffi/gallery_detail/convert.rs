//! The detail screen's view data as the records of the surface.

use ehviewer_domain::contracts::{GalleryTag, GalleryTagPower, GalleryTagVote};
use ehviewer_domain::download::DownloadState;
use ehviewer_domain::entry_actions::NOT_FAVORITED;
use ehviewer_domain::gallery_rules::suitable_title;
use ehviewer_i18n::{Arg, Catalog, Locale, Plural, Str};
use ehviewer_screens::gallery_detail::{
    Body, CommentsFooter, CommentsPreview as Previewed, Content, Detail, GalleryDetailModel,
    LoadState, Loaded, UpdateCard, UpdateKind,
};

use std::sync::Arc;

use super::super::access::text;
use super::super::appearance::CategoryColor;
use super::super::comments::Cards;
use super::super::gallery_list::actions_snapshot;
use super::super::images::{PreviewKey, ThumbnailKey};
use super::super::rows::Held;
use super::super::update;
use super::dialogs::{dialog, info_rows, notice, rating_text};
use super::records::{
    CommentsPreview, DetailBody, DetailContent, DetailLabels, DetailPage, DetailSnapshot,
    DetailState, DetailTag, DetailTagGroup, DetailUpdateCard, InfoCard, PreviewCell, PreviewState,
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

/// What was last made of the page's tags and comments preview, which is made
/// again only when its [`Key`] moved.
#[derive(Default)]
pub(super) struct Converted {
    key: Option<Key>,
    tags: Vec<DetailTagGroup>,
    comments: Option<CommentsPreview>,
}

/// What the converted tags and comments read from.
#[derive(Clone, Copy, Eq, PartialEq)]
struct Key {
    revision: u64,
    locale: Locale,
    /// Whether the tags are translated, which starts once the dictionary
    /// loaded.
    translating: bool,
    votes: bool,
}

impl Converted {
    fn update(
        &mut self,
        catalog: Catalog,
        clock: Option<&Arc<dyn Clock>>,
        model: &GalleryDetailModel,
    ) {
        let key = Key {
            revision: model.page_revision(),
            locale: catalog.locale(),
            translating: model.translate_tag("").is_some(),
            votes: model.shows_vote_status(),
        };
        if self.key == Some(key) {
            return;
        }
        self.key = Some(key);
        self.tags = tags(model, key.votes);
        self.comments = model
            .comments_preview()
            .map(|preview| comments(catalog, clock, &preview));
    }
}

fn tags(model: &GalleryDetailModel, votes: bool) -> Vec<DetailTagGroup> {
    model
        .tag_groups()
        .iter()
        .map(|group| {
            let mut namespace = None;
            let tags = group
                .tags
                .iter()
                .map(|tag| {
                    let value = format!("{}:{}", group.namespace, tag.text);
                    let text = model.translate_tag(&value).map(|(translated, text)| {
                        namespace.get_or_insert(translated);
                        text
                    });
                    detail_tag(value, tag, text, votes)
                })
                .collect();
            DetailTagGroup {
                namespace: namespace.unwrap_or_else(|| group.namespace.clone()),
                tags,
            }
        })
        .collect()
}

/// The chip of `tag`, named `value` as `namespace:text`, with its
/// translation when there is one; while `votes` show, a solid tag is underlined
/// and a voted one marked.
pub(super) fn detail_tag(
    value: String,
    tag: &GalleryTag,
    translation: Option<String>,
    votes: bool,
) -> DetailTag {
    let vote = match tag.vote {
        GalleryTagVote::None => None,
        GalleryTagVote::Up => Some("+1"),
        GalleryTagVote::Down => Some("-1"),
    };
    DetailTag {
        value,
        text: translation.unwrap_or_else(|| tag.text.clone()),
        weak: tag.power == GalleryTagPower::Weak,
        solid: votes && tag.power == GalleryTagPower::Solid,
        vote: vote.filter(|_| votes).map(str::to_owned),
    }
}

fn comments(
    catalog: Catalog,
    clock: Option<&Arc<dyn Clock>>,
    preview: &Previewed,
) -> CommentsPreview {
    let cards = Cards::new(catalog, clock);
    CommentsPreview {
        comments: preview
            .comments
            .iter()
            .map(|comment| cards.preview(comment))
            .collect(),
        footer: text(
            catalog,
            match preview.footer {
                CommentsFooter::NoComments => Str::NoComments,
                CommentsFooter::NoMoreComments => Str::NoMoreComments,
                CommentsFooter::MoreComments => Str::MoreComment,
            },
        ),
    }
}

fn preview_cell(model: &GalleryDetailModel, position: usize) -> PreviewCell {
    PreviewCell {
        position: i32::try_from(position).unwrap_or(i32::MAX),
        image: model
            .preview(position)
            .and_then(|item| item.thumbnail)
            .as_ref()
            .map(PreviewKey::of),
    }
}

fn page(
    catalog: Catalog,
    model: &GalleryDetailModel,
    loaded: &Loaded,
    held: Held,
    converted: &Converted,
) -> DetailPage {
    let favorited = loaded.favorite.slot != NOT_FAVORITED;
    let (patch, previews) =
        held.patch(model.preview_changes(), model.preview_count(), |position| {
            preview_cell(model, position)
        });
    DetailPage {
        newer_versions: loaded
            .newer_versions
            .iter()
            .map(|version| {
                // The page does not list the newest version the host knows.
                if version.title.is_empty() && version.posted.is_empty() {
                    return text(catalog, Str::NewerVersionUnnamed);
                }
                catalog
                    .format(
                        Str::NewerVersionTitle,
                        &[Arg::Text(&version.title), Arg::Text(&version.posted)],
                    )
                    .unwrap_or_default()
            })
            .collect(),
        update: loaded.update.map(|card| update_card(catalog, card)),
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
        tags: converted.tags.clone(),
        no_tags_text: text(catalog, Str::NoTags),
        comments: converted.comments.clone(),
        previews,
        patch,
        previews_state: match &loaded.previews_state {
            LoadState::Idle => PreviewState::Idle,
            LoadState::Loading => PreviewState::Loading,
            LoadState::Failed(failure) => PreviewState::Failed {
                message: failure.text(catalog),
            },
        },
    }
}

pub(super) fn update_card(catalog: Catalog, card: UpdateCard) -> DetailUpdateCard {
    let (replaces_line, title) = match card.kind {
        UpdateKind::Downloaded => (true, Str::NewerVersionAvailable),
        UpdateKind::Earlier => (false, Str::EarlierVersionDownloaded),
    };
    DetailUpdateCard {
        replaces_line,
        title: text(catalog, title),
        verdict: if card.checking {
            Some(text(catalog, Str::UpdateChecking))
        } else {
            card.reuse.map(|reuse| update::verdict(catalog, reuse))
        },
        checking: card.checking,
        button: text(catalog, Str::DownloadUpdate),
    }
}

fn content(
    catalog: Catalog,
    clock: Option<&Arc<dyn Clock>>,
    model: &GalleryDetailModel,
    content: &Content,
    held: Held,
    converted: &mut Converted,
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
            Detail::Loaded(loaded) => {
                converted.update(catalog, clock, model);
                DetailState::Loaded {
                    page: page(catalog, model, loaded, held, converted),
                }
            }
        },
    }
}

pub(super) fn snapshot(
    model: &GalleryDetailModel,
    catalog: Catalog,
    clock: Option<&Arc<dyn Clock>>,
    held: Held,
    converted: &mut Converted,
) -> DetailSnapshot {
    let view = model.view();
    let (title, cover, body) = match &view.body {
        Body::Loading => (String::new(), String::new(), DetailBody::Loading),
        Body::Failed(failure) => (
            String::new(),
            String::new(),
            DetailBody::Failed {
                message: failure.text(catalog),
            },
        ),
        Body::Content(shown) => (
            suitable_title(
                Some(&shown.gallery.title),
                shown.gallery.title_japanese.as_deref(),
                model.japanese_title(),
            )
            .to_owned(),
            shown.cover.url.clone(),
            DetailBody::Content {
                content: content(catalog, clock, model, shown, held, converted),
            },
        ),
    };
    let (dialog, read_offer) = view.dialog.as_ref().map_or((None, None), |asked| {
        dialog(catalog, || info_rows(catalog, model, &cover), asked)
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
        busy: view.busy.then(|| text(catalog, Str::PleaseWait)),
        read_offer,
        notice: view.notice.as_ref().map(|shown| notice(catalog, shown)),
        actions: actions_snapshot(catalog, &view.actions),
        web_url: model.url().to_owned(),
        update: view
            .update
            .as_ref()
            .map(|shown| update::dialog(catalog, shown)),
    }
}
