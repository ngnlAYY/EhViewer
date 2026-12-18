use ehviewer_domain::contracts::GalleryPreview;

use super::*;

#[test]
fn a_card_crops_images_within_the_aspect_range() {
    assert!(prefers_crop(1, 2));
    assert!(prefers_crop(4, 5));
    assert!(prefers_crop(3, 5));
    assert!(!prefers_crop(1, 1));
    assert!(!prefers_crop(1, 3));
    assert!(!prefers_crop(1, 0));
    assert!(!prefers_crop(0, 0));
}

#[test]
fn a_gallery_cover_uses_its_key_for_both_caches_and_the_site_url() {
    let public = Request::gallery("ab/cd/key-jpg_250.jpg", false, None);
    assert_eq!(public.url, "https://ehgt.org/ab/cd/key-jpg_250.jpg");
    assert_eq!(public.memory_cache_key(), Some("ab/cd/key-jpg_250.jpg"));
    assert_eq!(public.disk_cache_key(), "ab/cd/key-jpg_250.jpg");
    assert_eq!(public.crossfade_millis, Some(CROSSFADE_MILLIS));
    assert!(public.allow_hardware && !public.crop_border);
    assert_eq!(public.hardware_threshold, DEFAULT_HARDWARE_THRESHOLD);
    let ex = Request::gallery("ab/key.webp", true, None);
    assert_eq!(ex.url, "https://s.exhentai.org/ab/key.webp");
}

#[test]
fn a_cover_carries_the_download_of_its_gallery() {
    let download = Download {
        gid: 7,
        dirname: Some("7-Title".to_owned()),
        stored_key: None,
        first_page: false,
    };
    let request = Request::gallery("k.jpg", false, Some(download.clone()));
    assert_eq!(request.download, Some(download));
}

#[test]
fn a_standalone_preview_is_keyed_like_a_thumbnail_without_a_clip() {
    let preview = GalleryPreview::v1("https://ehgt.org/t/ab/cd/key_l.jpg", 0, "tok");
    let request = Request::preview(&preview);
    assert_eq!(request.memory_cache_key(), Some("t/ab/cd/key_l.jpg"));
    assert_eq!(request.clip, None);
    assert_eq!(request.url, "https://ehgt.org/t/ab/cd/key_l.jpg");
}

#[test]
fn the_previews_of_one_sprite_share_a_key_and_carry_their_clips() {
    let url = "https://x.hath.network/cm/token1/123-1.webp";
    let first = Request::preview(&GalleryPreview::v2(url, 0, "", 0, 200, 282));
    let second = Request::preview(&GalleryPreview::v2(url, 1, "", 200, 200, 282));
    assert_eq!(first.memory_cache_key(), second.memory_cache_key());
    assert_eq!(first.disk_cache_key(), "$m/123-1");
    assert_eq!(
        first.clip,
        Some(Clip {
            x: 0,
            width: 199,
            height: 281
        })
    );
    assert_eq!(second.clip.map(|clip| clip.x), Some(200));
}

#[test]
fn a_sprite_clip_decides_the_crop_from_its_own_size() {
    let narrow = Clip {
        x: 0,
        width: 99,
        height: 199,
    };
    let square = Clip {
        x: 0,
        width: 99,
        height: 99,
    };
    assert!(narrow.prefers_crop());
    assert!(!square.prefers_crop());
}

#[test]
fn a_plain_url_request_has_no_explicit_keys() {
    let request = Request::url("https://example.org/a.png");
    assert_eq!(request.memory_key, None);
    assert_eq!(
        request.memory_cache_key(),
        Some("https://example.org/a.png")
    );
    assert_eq!(request.disk_cache_key(), "https://example.org/a.png");
}

#[test]
fn a_comment_image_does_not_crossfade() {
    assert_eq!(
        Request::comment_image("https://e.org/i.gif").crossfade_millis,
        None
    );
}

#[test]
fn just_download_skips_the_memory_cache_and_decoding() {
    let request = Request::gallery("k.jpg", false, None).just_download();
    assert_eq!(request.memory_cache_key(), None);
    assert_eq!(request.decode, Decode::Discard);
    assert_eq!(request.disk_policy, CachePolicy::ENABLED);
    assert_eq!(request.memory_key.as_deref(), Some("k.jpg"));
}
