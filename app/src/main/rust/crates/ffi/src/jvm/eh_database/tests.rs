use std::fs;

use ehviewer_storage::writer::{JournalMode, Platform};
use serde::{Serialize, de::DeserializeOwned};

use super::backup::{ImportArgs, ImportedWire};
use super::paging::{InitialPageWire, LoadArgs, RefreshKeyArgs};
use super::wire::{
    ArtistWire, DirnameWire, DownloadInfoWire, DownloadWire, FilterWire, GalleryWire,
    GroupCountWire, LabelWire, PageWire, QuickSearchWire,
};
use super::{call, open};

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct GidPage {
    gid: i64,
    page: i32,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct GidSlot {
    gid: i64,
    slot: i32,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct GidArtists {
    gid: i64,
    artists: Vec<ArtistWire>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct KeywordLimit {
    keyword: String,
    limit: i32,
}

fn op<A: Serialize>(code: i32, args: &A) -> Vec<u8> {
    call(code, &serde_cbor::to_vec(args).unwrap()).unwrap()
}

fn bare(code: i32) -> Vec<u8> {
    call(code, &[]).unwrap()
}

fn get<R: DeserializeOwned>(bytes: &[u8]) -> R {
    serde_cbor::from_slice(bytes).unwrap()
}

fn changed() -> Vec<i64> {
    get(&bare(503))
}

fn gallery(gid: i64) -> GalleryWire {
    GalleryWire {
        gid,
        token: format!("token{gid}"),
        title: Some(format!("Gallery {gid}")),
        title_jpn: None,
        thumb_key: None,
        category: 2,
        posted: None,
        uploader: None,
        rating: 4.5,
        simple_tags: None,
        pages: 3,
        simple_language: None,
        favorite_slot: -2,
    }
}

fn load(
    list: i32,
    title: Option<&str>,
    kind: i32,
    key: Option<i32>,
    item_count: Option<i32>,
) -> LoadArgs {
    LoadArgs {
        list,
        title: title.map(str::to_owned),
        kind,
        key,
        load_size: 10,
        item_count,
    }
}

fn first_page(list: i32, title: Option<&str>) -> InitialPageWire {
    get::<Option<InitialPageWire>>(&op(401, &load(list, title, 0, None, None))).unwrap()
}

fn download(gid: i64, label: &str) -> DownloadInfoWire {
    DownloadInfoWire {
        gallery: gallery(gid),
        dirname: None,
        artists: vec![],
        download: DownloadWire {
            gid,
            state: 3,
            legacy: 0,
            time: 5,
            label: Some(label.to_owned()),
        },
    }
}

fn library_ops() {
    let favorites: i64 = get(&op(501, &3));
    let history: i64 = get(&op(501, &4));
    let progress: i64 = get(&op(501, &0));
    assert!(call(501, &serde_cbor::to_vec(&99).unwrap()).is_err());
    op(109, &vec![gallery(1), gallery(2)]);
    assert_eq!(get::<i32>(&bare(110)), 2);
    assert!(get::<bool>(&op(108, &1_i64)));
    assert!(!get::<bool>(&op(108, &3_i64)));
    assert!(get::<Option<GalleryWire>>(&bare(106)).is_some());
    assert!(changed().contains(&favorites));
    op(111, &gallery(1));
    let after_history = changed();
    assert!(after_history.contains(&history) && !after_history.contains(&favorites));
    let first = first_page(0, None);
    assert_eq!((first.item_count, first.page.data.len()), (1, 1));
    let next: Option<PageWire> = get(&op(402, &load(0, None, 2, Some(1), Some(1))));
    assert!(next.unwrap().data.is_empty());
    let negative: Option<PageWire> = get(&op(402, &load(0, None, 2, Some(-3), Some(1))));
    assert!(negative.is_none());
    assert_eq!(first_page(1, Some("Gallery")).item_count, 2);
    for bad in [
        load(0, None, 1, None, Some(1)),
        load(0, None, 2, None, Some(1)),
        load(0, None, 9, None, Some(1)),
        load(5, None, 0, None, Some(1)),
        load(0, None, 0, None, None),
    ] {
        assert!(call(402, &serde_cbor::to_vec(&bad).unwrap()).is_err());
    }
    let key = |anchor| {
        get::<Option<i32>>(&op(
            403,
            &RefreshKeyArgs {
                anchor,
                initial_load_size: 30,
            },
        ))
    };
    assert_eq!(
        (key(Some(25)), key(Some(3)), key(None)),
        (Some(10), Some(0), None)
    );
    op(104, &GidPage { gid: 1, page: 7 });
    assert_eq!(get::<i32>(&op(103, &1_i64)), 7);
    assert!(changed().contains(&progress));
    bare(105);
    assert_eq!(get::<i32>(&op(103, &1_i64)), 0);
    op(112, &GidSlot { gid: 1, slot: 3 });
    assert_eq!(first_page(0, None).page.data[0].favorite_slot, 3);
    let renamed = GalleryWire {
        title: Some("Renamed".to_owned()),
        ..gallery(1)
    };
    op(102, &vec![renamed]);
    assert_eq!(
        first_page(0, None).page.data[0].title.as_deref(),
        Some("Renamed")
    );
    op(101, &gallery(5));
    op(113, &1_i64);
    assert_eq!(first_page(0, None).item_count, 0);
    op(111, &gallery(2));
    bare(114);
    assert_eq!(first_page(0, None).item_count, 0);
    op(107, &vec![1_i64, 2]);
    assert_eq!(get::<i32>(&bare(110)), 0);
    assert!(get::<Option<GalleryWire>>(&bare(106)).is_none());
    op(502, &progress);
    op(502, &progress);
}

fn download_ops() {
    let added: LabelWire = get(&op(
        302,
        &LabelWire {
            label: "Lab".to_owned(),
            position: 0,
            id: Some(99),
        },
    ));
    assert!(added.id.is_some_and(|id| id != 99));
    let search = KeywordLimit {
        keyword: "lA".to_owned(),
        limit: 5,
    };
    assert_eq!(get::<Vec<String>>(&op(305, &search)), ["Lab"]);
    op(
        303,
        &vec![LabelWire {
            position: 0,
            ..added.clone()
        }],
    );
    assert_eq!(get::<Vec<LabelWire>>(&bare(301)).len(), 1);
    let by_label: i64 = get(&op(501, &1));
    let by_artist: i64 = get(&op(501, &2));
    let info = download(9, "Lab");
    op(203, &info);
    op(
        210,
        &GidArtists {
            gid: 9,
            artists: vec![ArtistWire {
                gid: 9,
                artist: "kapuri".to_owned(),
            }],
        },
    );
    op(
        206,
        &DirnameWire {
            gid: 9,
            dirname: "9-G".to_owned(),
        },
    );
    let infos: Vec<DownloadInfoWire> = get(&bare(201));
    assert_eq!(infos.len(), 1);
    assert_eq!(
        (infos[0].artists.clone(), infos[0].dirname.clone()),
        (vec!["kapuri".to_owned()], Some("9-G".to_owned()))
    );
    assert_eq!(
        get::<Option<String>>(&op(205, &9_i64)).as_deref(),
        Some("9-G")
    );
    let label_counts: Vec<GroupCountWire> = get(&bare(208));
    assert!(
        label_counts
            == [GroupCountWire {
                key: Some("Lab".to_owned()),
                count: 1
            }]
    );
    let artist_counts: Vec<GroupCountWire> = get(&bare(209));
    assert!(
        artist_counts
            == [GroupCountWire {
                key: Some("kapuri".to_owned()),
                count: 1
            }]
    );
    let notified = changed();
    assert!(notified.contains(&by_label) && notified.contains(&by_artist));
    op(
        202,
        &vec![DownloadWire {
            state: 0,
            ..info.download.clone()
        }],
    );
    assert_eq!(
        get::<Vec<DownloadInfoWire>>(&bare(201))[0].download.state,
        0
    );
    op(304, &added);
    assert!(get::<Vec<GroupCountWire>>(&bare(208))[0].key.is_none());
    op(207, &9_i64);
    assert!(get::<Option<String>>(&op(205, &9_i64)).is_none());
    op(204, &vec![info]);
    assert!(get::<Vec<DownloadInfoWire>>(&bare(201)).is_empty());
}

fn list_ops() {
    let search = QuickSearchWire {
        id: None,
        name: "Q".to_owned(),
        mode: 1,
        category: 2,
        keyword: Some("k".to_owned()),
        advance_search: 0,
        min_rating: 0,
        page_from: 0,
        page_to: 0,
        position: 0,
    };
    let id: i64 = get(&op(307, &search));
    let rows: Vec<QuickSearchWire> = get(&bare(306));
    assert_eq!(rows[0].id, Some(id));
    op(
        309,
        &vec![QuickSearchWire {
            name: "R".to_owned(),
            ..rows[0].clone()
        }],
    );
    assert_eq!(get::<Vec<QuickSearchWire>>(&bare(306))[0].name, "R");
    op(308, &rows[0]);
    assert!(get::<Vec<QuickSearchWire>>(&bare(306)).is_empty());
    let filter = FilterWire {
        mode: 2,
        text: "t".to_owned(),
        enable: true,
        id: None,
    };
    let added = get::<Option<FilterWire>>(&op(311, &filter)).unwrap();
    assert!(added.id.is_some());
    assert!(get::<Option<FilterWire>>(&op(311, &filter)).is_none());
    op(
        313,
        &FilterWire {
            enable: false,
            ..added.clone()
        },
    );
    assert!(!get::<Vec<FilterWire>>(&bare(310))[0].enable);
    op(312, &added);
    assert!(get::<Vec<FilterWire>>(&bare(310)).is_empty());
    let bad = FilterWire { mode: 6, ..filter };
    assert!(call(311, &serde_cbor::to_vec(&bad).unwrap()).is_err());
}

fn backup_ops(directory: &std::path::Path) {
    op(
        302,
        &LabelWire {
            label: "Lab2".to_owned(),
            position: 0,
            id: None,
        },
    );
    op(203, &download(10, "Lab2"));
    let export = directory.join("export.db");
    let written: u64 = get(&op(601, &export.to_str().unwrap()));
    let bytes = fs::read(&export).unwrap();
    assert!(written > 0 && bytes.starts_with(b"SQLite format 3\0"));
    op(204, &vec![download(10, "Lab2")]);
    let labels: Vec<LabelWire> = get(&bare(301));
    op(304, &labels[0]);
    let scratch = directory.join("tmp.db");
    let args = |source: &std::path::Path| ImportArgs {
        source: source.to_str().unwrap().to_owned(),
        scratch: scratch.to_str().unwrap().to_owned(),
    };
    let imported: ImportedWire = get(&op(602, &args(&export)));
    assert!(imported.error.is_none() && !scratch.exists());
    assert_eq!((imported.labels.len(), imported.downloads.len()), (1, 1));
    assert_eq!(imported.downloads[0].download.gid, 10);
    assert!(
        call(
            602,
            &serde_cbor::to_vec(&args(&directory.join("missing.db"))).unwrap()
        )
        .is_err()
    );
    let garbage = directory.join("garbage.db");
    fs::write(&garbage, b"not a database").unwrap();
    let failed: ImportedWire = get(&op(602, &args(&garbage)));
    assert!(failed.error.is_some() && failed.labels.is_empty());
    assert!(call(601, &serde_cbor::to_vec(&"/nonexistent/dir/x.db").unwrap()).is_err());
}

#[test]
fn one_process_writer_runs_every_ehdb_op() {
    assert!(call(110, &[]).is_err());
    let unopened = RefreshKeyArgs {
        anchor: Some(4),
        initial_load_size: 2,
    };
    assert_eq!(get::<Option<i32>>(&op(403, &unopened)), Some(3));
    let directory = std::env::temp_dir().join(format!("eh-ffi-eh-database-{}", std::process::id()));
    fs::create_dir_all(&directory).unwrap();
    let platform = || Platform {
        journal: JournalMode::WriteAheadLogging,
        page_size: 4096,
        locale: "en_US".to_owned(),
    };
    open(&directory.join("eh.db"), platform()).unwrap();
    open(&directory.join("other.db"), platform()).unwrap();
    assert!(!directory.join("other.db").exists());
    library_ops();
    download_ops();
    list_ops();
    backup_ops(&directory);
    for code in [0, 99, 115, 211, 314, 404, 504, 603, 700] {
        assert!(call(code, &[]).is_err());
    }
    assert!(call(101, &[0xff]).is_err());
    fs::remove_dir_all(&directory).unwrap();
}
