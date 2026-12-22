use super::*;
use crate::request::Download;

fn device(sdk: u32) -> Device {
    Device {
        sdk,
        screen_width: 1080,
        screen_height: 2400,
    }
}

#[test]
fn images_load_at_their_original_size_without_rewriting_or_cropping() {
    let options = options(device(34), &Request::url("u"));
    assert_eq!(options.target_edge, u32::MAX);
    assert_eq!(options.hardware_threshold, u32::MAX);
    assert!(options.hardware_supported);
    assert!(!options.gif_delay_workaround);
    assert!(!options.crop_border);
}

#[test]
fn a_cover_from_a_first_page_is_shrunk() {
    let mut request = Request::url("u");
    request.download = Some(Download {
        gid: 7,
        dirname: None,
        stored_key: None,
        first_page: true,
    });
    assert_eq!(
        options(device(34), &request).target_edge,
        FIRST_PAGE_COVER_EDGE
    );
}

#[test]
fn devices_before_api_26_have_no_hardware() {
    assert!(!options(device(25), &Request::url("u")).hardware_supported);
}
