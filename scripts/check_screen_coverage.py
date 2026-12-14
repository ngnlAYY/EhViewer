#!/usr/bin/env python3
"""Gate the C5 screen state owners independently at 95%."""
if __package__:
    from .check_p3_coverage import main
else:
    import sys
    from pathlib import Path

    sys.path.insert(0, str(Path(__file__).resolve().parents[1]))
    from scripts.check_p3_coverage import main

OWNERS = (
    ("eh_domain", "screen::about", "crates/eh_domain/src/screen/about.rs"),
    ("eh_domain", "screen::advanced", "crates/eh_domain/src/screen/advanced.rs"),
    ("eh_domain", "screen::common_operations", "crates/eh_domain/src/screen/common_operations.rs"),
    ("eh_domain", "screen::download", "crates/eh_domain/src/screen/download.rs"),
    ("eh_domain", "screen::eh_settings", "crates/eh_domain/src/screen/eh_settings.rs"),
    ("eh_domain", "screen::favorites", "crates/eh_domain/src/screen/favorites.rs"),
    ("eh_domain", "screen::filter", "crates/eh_domain/src/screen/filter.rs"),
    ("eh_domain", "screen::gallery_comments", "crates/eh_domain/src/screen/gallery_comments.rs"),
    ("eh_domain", "screen::gallery_detail", "crates/eh_domain/src/screen/gallery_detail.rs"),
    ("eh_domain", "screen::gallery_detail_body", "crates/eh_domain/src/screen/gallery_detail_body.rs"),
    ("eh_domain", "screen::gallery_list", "crates/eh_domain/src/screen/gallery_list.rs"),
    ("eh_domain", "screen::history", "crates/eh_domain/src/screen/history.rs"),
    ("eh_domain", "screen::image_limits", "crates/eh_domain/src/screen/image_limits.rs"),
    ("eh_domain", "screen::image_search", "crates/eh_domain/src/screen/image_search.rs"),
    ("eh_domain", "screen::list_paging", "crates/eh_domain/src/screen/list_paging.rs"),
    ("eh_domain", "screen::list_pull", "crates/eh_domain/src/screen/list_pull.rs"),
    ("eh_domain", "screen::list_selection", "crates/eh_domain/src/screen/list_selection.rs"),
    ("eh_domain", "screen::page_actions", "crates/eh_domain/src/screen/page_actions.rs"),
    ("eh_domain", "screen::quick_searches", "crates/eh_domain/src/screen/quick_searches.rs"),
    ("eh_domain", "screen::privacy", "crates/eh_domain/src/screen/privacy.rs"),
    ("eh_domain", "screen::progress", "crates/eh_domain/src/screen/progress.rs"),
    ("eh_domain", "screen::reader", "crates/eh_domain/src/screen/reader.rs"),
    ("eh_domain", "screen::search_bar", "crates/eh_domain/src/screen/search_bar.rs"),
    ("eh_domain", "screen::security", "crates/eh_domain/src/screen/security.rs"),
    ("eh_domain", "screen::sign_in", "crates/eh_domain/src/screen/sign_in.rs"),
    ("eh_domain", "screen::web_view_sign_in", "crates/eh_domain/src/screen/web_view_sign_in.rs"),
)

if __name__ == "__main__":
    main(OWNERS, "screen")
