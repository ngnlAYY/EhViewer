//! Page tokens: from the metadata, the multi-page viewer or the preview pages.

use ehviewer_net::gallery::request::{Navigation, navigation_url};

use super::Queen;
use crate::den::signed;
use crate::error::Failure;
use crate::info;
use ehviewer_locks::Locked;

impl Queen {
    /// The token of page `index`; `None` when the metadata is unavailable, the
    /// index is outside the gallery or no source knows the token. The preview
    /// pages are asked twice because their size may have changed.
    pub(super) async fn p_token(&self, index: i64) -> Option<String> {
        let index = usize::try_from(index)
            .ok()
            .filter(|index| *index < self.size())?;
        let known = {
            let info = self.info.locked();
            info.as_ref()?.p_token_map.get(&signed(index)).cloned()
        };
        if known.is_some() {
            return known;
        }
        // Reused pages make no pause, so while there are some the site reads of
        // the tokens keep the pace themselves.
        if self.earlier.active() {
            self.throttle().await;
        }
        if let Some(token) = self.token_from_viewer(index).await {
            return Some(token);
        }
        if let Some(token) = self.token_from_previews(index).await {
            return Some(token);
        }
        self.token_from_previews(index).await
    }

    async fn token_from_viewer(&self, index: usize) -> Option<String> {
        if !self.config.mpv_available {
            return None;
        }
        let (gid, token) = self.identity();
        let tokens = match self
            .services
            .engine
            .page_tokens(self.site(), gid, &token)
            .await
        {
            Ok(tokens) => tokens,
            Err(error) => {
                log::warn!("viewer tokens unavailable: {error}");
                return None;
            }
        };
        let mut info = self.info.locked();
        let info = info.as_mut()?;
        for (position, token) in tokens.into_iter().enumerate() {
            info.p_token_map.insert(signed(position), token);
        }
        info.p_token_map.get(&signed(index)).cloned()
    }

    async fn token_from_previews(&self, index: usize) -> Option<String> {
        let (gid, token) = self.identity();
        let preview_index = {
            let info = self.info.locked();
            info::preview_index(info.as_ref()?, signed(index))
        };
        let url = navigation_url(
            self.site(),
            &Navigation::Detail {
                gid,
                token,
                index: preview_index,
                all_comments: false,
            },
        );
        let page = match self.services.engine.previews(self.site(), &url).await {
            Ok(page) => page,
            Err(error) => {
                log::warn!("preview page unavailable: {error}");
                return None;
            }
        };
        let mut info = self.info.locked();
        let info = info.as_mut()?;
        if info::apply_previews(info, preview_index, &page.previews).is_err() {
            return None;
        }
        info.p_token_map.get(&signed(index)).cloned()
    }

    /// Reads the metadata from the first preview page.
    pub(super) async fn info_from_previews(
        &self,
    ) -> Result<ehviewer_domain::spider_info::SpiderInfo, Failure> {
        let (gid, token) = self.identity();
        let url = navigation_url(
            self.site(),
            &Navigation::Detail {
                gid,
                token: token.clone(),
                index: 0,
                all_comments: false,
            },
        );
        let page = self
            .services
            .engine
            .previews(self.site(), &url)
            .await
            .map_err(Failure::Engine)?;
        let mut info = ehviewer_domain::spider_info::SpiderInfo {
            gid,
            token,
            pages: page.total,
            p_token_map: std::collections::BTreeMap::new(),
            preview_per_page: -1,
        };
        // The first preview page is applied without needing any previews.
        info::apply_previews(&mut info, 0, &page.previews)
            .expect("the first preview page needs no previews");
        Ok(info)
    }
}
