"""Independent production-owner gates for the existing application's next Rust slices."""
try:
    from .check_p3_coverage import main
except ImportError:
    from check_p3_coverage import main

OWNERS = (
    ("eh_domain", "preview_paging", "crates/eh_domain/src/preview_paging/mod.rs"),
    ("eh_domain", "gallery_actions", "crates/eh_domain/src/gallery_actions/mod.rs"),
    ("eh_domain", "display_rules", "crates/eh_domain/src/display_rules/mod.rs"),
    ("eh_domain", "reader_navigation", "crates/eh_domain/src/reader_navigation/mod.rs"),
    ("eh_domain", "thumbnail_flow", "crates/eh_domain/src/thumbnail_flow/mod.rs"),
    ("eh_domain", "quick_search", "crates/eh_domain/src/quick_search/mod.rs"),
    ("eh_domain", "list_order", "crates/eh_domain/src/list_order/mod.rs"),
    ("eh_domain", "favorite_batch", "crates/eh_domain/src/favorite_batch/mod.rs"),
    ("eh_domain", "download_startup", "crates/eh_domain/src/download_startup/mod.rs"),
    ("eh_domain", "catalog_state", "crates/eh_domain/src/catalog_state/mod.rs"),
    ("eh_domain", "label_rules", "crates/eh_domain/src/label_rules/mod.rs"),
    ("eh_domain", "entry_actions", "crates/eh_domain/src/entry_actions/mod.rs"),
    ("eh_domain", "download_files", "crates/eh_domain/src/download_files/mod.rs"),
    ("eh_archive", "update_package", "crates/eh_archive/src/update_package/mod.rs"),
    ("eh_image", "crop_policy", "crates/eh_image/src/crop_policy/mod.rs"),
    ("eh_domain", "comment_display", "crates/eh_domain/src/comment_display/mod.rs"),
)

if __name__ == "__main__":
    main(OWNERS, "followup")
