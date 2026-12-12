use super::{
    ArtistWire, DirnameWire, DownloadInfoWire, DownloadWire, FilterWire, GalleryWire,
    GroupCountWire, LabelWire, PageWire, QuickSearchWire,
};
use ehviewer_storage::downloads::{Artist, Dirname, Download, DownloadInfo, GroupCount};
use ehviewer_storage::library::Gallery;
use ehviewer_storage::lists::{DownloadLabel, Filter, QuickSearch};
use ehviewer_storage::paging::Page;
use serde::{Serialize, de::DeserializeOwned};
use std::fmt::Write as _;

/// Shared with `EhDatabaseWireTest.kt`: Kotlin encodes the same bytes.
const GALLERY: &str = "ad636769641a0012d68765746f6b656e6a30613162326333643465657469746c65685469746c6520cea3687469746c654a706ef6687468756d624b65796561622f63646863617465676f72790266706f7374656470323032362d31322d31322031303a32386875706c6f61646572f666726174696e67fa405333336a73696d706c65546167738263663a61636d3a626570616765730d6e73696d706c654c616e6775616765625a486c6661766f72697465536c6f7421";
/// Rust writes 4.5 as a half; Kotlin must read it.
const GALLERY_HALF: &str = "ad636769641a0012d68765746f6b656e6a30613162326333643465657469746c65685469746c6520cea3687469746c654a706ef6687468756d624b65796561622f63646863617465676f72790266706f7374656470323032362d31322d31322031303a32386875706c6f61646572f666726174696e67f944806a73696d706c65546167738263663a61636d3a626570616765730d6e73696d706c654c616e6775616765625a486c6661766f72697465536c6f7421";
const DOWNLOAD_INFO: &str = "a46767616c6c657279ad636769641a0012d68765746f6b656e6a30613162326333643465657469746c65685469746c6520cea3687469746c654a706ef6687468756d624b65796561622f63646863617465676f72790266706f7374656470323032362d31322d31322031303a32386875706c6f61646572f666726174696e67fa405333336a73696d706c65546167738263663a61636d3a626570616765730d6e73696d706c654c616e6775616765625a486c6661766f72697465536c6f7421676469726e616d656d313233343536372d5469746c65676172746973747381666b617075726968646f776e6c6f6164a5636769641a0012d68765737461746503666c6567616379006474696d651b000001a26a419846656c6162656cf6";
const LABEL: &str = "a3656c6162656c634c616268706f736974696f6e0162696407";
const QUICK_SEARCH: &str = "aa626964f6646e616d656151646d6f6465016863617465676f727902676b6579776f7264616b6d616476616e636553656172636803696d696e526174696e6704687061676546726f6d056670616765546f0668706f736974696f6e07";
const FILTER: &str = "a4646d6f6465056474657874617466656e61626c65f462696409";
const GROUP: &str = "a2636b6579f665636f756e7402";
const ARTIST: &str = "a2636769641a0012d68766617274697374666b6170757269";

fn gallery(rating: f32) -> GalleryWire {
    GalleryWire {
        gid: 1_234_567,
        token: "0a1b2c3d4e".to_owned(),
        title: Some("Title Σ".to_owned()),
        title_jpn: None,
        thumb_key: Some("ab/cd".to_owned()),
        category: 2,
        posted: Some("2026-12-12 10:28".to_owned()),
        uploader: None,
        rating,
        simple_tags: Some(vec!["f:a".to_owned(), "m:b".to_owned()]),
        pages: 13,
        simple_language: Some("ZH".to_owned()),
        favorite_slot: -2,
    }
}

fn download_info() -> DownloadInfoWire {
    DownloadInfoWire {
        gallery: gallery(3.3),
        dirname: Some("1234567-Title".to_owned()),
        artists: vec!["kapuri".to_owned()],
        download: DownloadWire {
            gid: 1_234_567,
            state: 3,
            legacy: 0,
            time: 1_797_079_013_446,
            label: None,
        },
    }
}

fn label() -> LabelWire {
    LabelWire {
        label: "Lab".to_owned(),
        position: 1,
        id: Some(7),
    }
}

fn quick_search() -> QuickSearchWire {
    QuickSearchWire {
        id: None,
        name: "Q".to_owned(),
        mode: 1,
        category: 2,
        keyword: Some("k".to_owned()),
        advance_search: 3,
        min_rating: 4,
        page_from: 5,
        page_to: 6,
        position: 7,
    }
}

fn filter() -> FilterWire {
    FilterWire {
        mode: 5,
        text: "t".to_owned(),
        enable: false,
        id: Some(9),
    }
}

fn artist() -> ArtistWire {
    ArtistWire {
        gid: 1_234_567,
        artist: "kapuri".to_owned(),
    }
}

fn group() -> GroupCountWire {
    GroupCountWire {
        key: None,
        count: 2,
    }
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().fold(String::new(), |mut text, byte| {
        write!(text, "{byte:02x}").unwrap();
        text
    })
}

fn unhex(text: &str) -> Vec<u8> {
    (0..text.len())
        .step_by(2)
        .map(|index| u8::from_str_radix(&text[index..index + 2], 16).unwrap())
        .collect()
}

fn round_trip<T: Serialize + DeserializeOwned + PartialEq>(value: &T, golden: &str) {
    assert_eq!(hex(&serde_cbor::to_vec(value).unwrap()), golden);
    assert!(serde_cbor::from_slice::<T>(&unhex(golden)).unwrap() == *value);
}

#[test]
fn rows_encode_to_the_shared_goldens_and_back() {
    round_trip(&gallery(3.3), GALLERY);
    round_trip(&gallery(4.5), GALLERY_HALF);
    round_trip(&download_info(), DOWNLOAD_INFO);
    round_trip(&label(), LABEL);
    round_trip(&quick_search(), QUICK_SEARCH);
    round_trip(&filter(), FILTER);
    round_trip(&group(), GROUP);
    round_trip(&artist(), ARTIST);
}

#[test]
fn kotlin_singles_and_unknown_fields_decode_as_kotlin_sends_them() {
    // Kotlin always writes a Float as a single: 4.5 is 0xfa40900000.
    let single = GALLERY_HALF.replace("f94480", "fa40900000");
    assert!(serde_cbor::from_slice::<GalleryWire>(&unhex(&single)).unwrap() == gallery(4.5));
    // An extra field is a contract break, not something to ignore.
    let extra = LABEL.replacen("a3", "a4", 1) + "6178f6";
    assert!(serde_cbor::from_slice::<LabelWire>(&unhex(&extra)).is_err());
}

#[test]
fn storage_rows_convert_both_ways() {
    let row = gallery(3.3);
    assert!(GalleryWire::from(Gallery::from(row.clone())) == row);
    let info = download_info();
    assert!(DownloadInfoWire::from(DownloadInfo::from(info.clone())) == info);
    assert!(DownloadWire::from(Download::from(info.download.clone())) == info.download);
    assert!(LabelWire::from(DownloadLabel::from(label())) == label());
    assert!(QuickSearchWire::from(QuickSearch::from(quick_search())) == quick_search());
    let dirname = Dirname::from(DirnameWire {
        gid: 4,
        dirname: "d".to_owned(),
    });
    assert_eq!((dirname.gid, dirname.dirname.as_str()), (4, "d"));
    let artist = Artist::from(artist());
    assert_eq!((artist.gid, artist.artist.as_str()), (1_234_567, "kapuri"));
    let count = GroupCountWire::from(GroupCount {
        key: Some("k".to_owned()),
        count: 3,
    });
    assert!(count.key.as_deref() == Some("k") && count.count == 3);
    for mode in 0..6 {
        let row = FilterWire { mode, ..filter() };
        assert!(FilterWire::from(Filter::try_from(row.clone()).unwrap()) == row);
    }
    for mode in [-1, 6] {
        assert!(Filter::try_from(FilterWire { mode, ..filter() }).is_err());
    }
    let page = PageWire::from(Page {
        data: vec![Gallery::from(row.clone())],
        prev_key: Some(1),
        next_key: None,
        items_before: 1,
        items_after: 0,
    });
    assert!(page.data == [row] && page.prev_key == Some(1) && page.next_key.is_none());
    assert_eq!((page.items_before, page.items_after), (1, 0));
}
