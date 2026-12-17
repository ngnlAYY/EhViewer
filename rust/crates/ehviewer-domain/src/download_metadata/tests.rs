use super::*;

fn snapshot(
    pages: i32,
    tags_missing: bool,
    artists_missing: bool,
    has_directory: bool,
) -> Snapshot {
    Snapshot {
        pages,
        tags_missing,
        artists_missing,
        has_directory,
    }
}
fn comic(penciller: Option<Vec<String>>) -> ComicFacts {
    ComicFacts {
        pages: -7,
        simple_tags: Some(vec!["group:g".into(), "artist:a".into()]),
        penciller,
    }
}
fn observation(index: usize, comic: Option<ComicFacts>, spider_pages: Option<i32>) -> Observation {
    Observation {
        index,
        comic,
        spider_pages,
    }
}

/// Reference branches for one row, written independently of the production code.
fn reference(entry: &Snapshot, fact: &Observation) -> Option<Patch> {
    if !entry.has_directory || !(entry.pages == 0 || entry.tags_missing || entry.artists_missing) {
        return None;
    }
    let update_gallery = entry.pages == 0 || entry.tags_missing;
    if let Some(comic) = &fact.comic {
        let artists = if entry.artists_missing {
            comic.penciller.clone()
        } else {
            None
        };
        if !update_gallery && artists.is_none() {
            return None;
        }
        Some(Patch {
            index: fact.index,
            pages: update_gallery.then_some(comic.pages),
            update_tags: update_gallery,
            simple_tags: if update_gallery {
                comic.simple_tags.clone()
            } else {
                None
            },
            persist_artists: artists.is_some(),
            artists,
            persist_gallery: update_gallery,
        })
    } else if entry.pages == 0 {
        fact.spider_pages.map(|pages| Patch {
            index: fact.index,
            pages: Some(pages),
            update_tags: false,
            simple_tags: None,
            artists: None,
            persist_gallery: true,
            persist_artists: false,
        })
    } else {
        None
    }
}

#[test]
fn all_missing_field_combinations_match_reference_including_negative_pages() {
    for pages in [i32::MIN, -1, 0, 9, i32::MAX] {
        for tags_missing in [false, true] {
            for artists_missing in [false, true] {
                for has_directory in [false, true] {
                    let entry = snapshot(pages, tags_missing, artists_missing, has_directory);
                    let entries = [entry.clone()];
                    let reads = plan_reads(&entries);
                    let expected_read =
                        has_directory && (pages == 0 || tags_missing || artists_missing);
                    assert_eq!(reads.len(), usize::from(expected_read));
                    if !expected_read {
                        continue;
                    }
                    assert_eq!(
                        reads[0],
                        ReadPlan {
                            index: 0,
                            spider_if_comic_missing: pages == 0
                        }
                    );
                    for penciller in [
                        None,
                        Some(Vec::new()),
                        Some(vec!["a".into(), "a".into(), "β".into()]),
                    ] {
                        for tags in [None, Some(Vec::new()), Some(vec!["group:g".into()])] {
                            let mut comic = comic(penciller.clone());
                            comic.simple_tags = tags;
                            let fact = observation(0, Some(comic), None);
                            assert_eq!(
                                plan_patches(&entries, std::slice::from_ref(&fact)).unwrap(),
                                reference(&entry, &fact).into_iter().collect::<Vec<_>>()
                            );
                        }
                    }
                    for spider_pages in [None, Some(i32::MIN), Some(0), Some(7), Some(i32::MAX)] {
                        if pages != 0 && spider_pages.is_some() {
                            continue;
                        }
                        let fact = observation(0, None, spider_pages);
                        assert_eq!(
                            plan_patches(&entries, std::slice::from_ref(&fact)).unwrap(),
                            reference(&entry, &fact).into_iter().collect::<Vec<_>>()
                        );
                    }
                }
            }
        }
    }
}
#[test]
fn comic_info_decoder_supplies_tags_and_duplicate_artists_without_new_projection() {
    let decoded = crate::comic_info::decode_xml(b"<ComicInfo><Writer>g</Writer><Penciller>a, a</Penciller><PageCount>3</PageCount></ComicInfo>").unwrap();
    let entries = [snapshot(0, true, true, true)];
    let observations = [observation(
        0,
        Some(ComicFacts {
            pages: decoded.page_count,
            simple_tags: decoded.simple_tags,
            penciller: decoded.penciller,
        }),
        None,
    )];
    let patch = plan_patches(&entries, &observations).unwrap().remove(0);
    assert_eq!(
        patch.simple_tags,
        Some(vec!["g".into(), "a".into(), "a".into()])
    );
    assert_eq!(patch.artists, Some(vec!["a".into(), "a".into()]));
}
#[test]
fn incomplete_complete_absent_directory_and_noop_observations_are_stable() {
    let entries = [
        snapshot(2, false, false, true),
        snapshot(0, true, true, false),
        snapshot(2, false, true, true),
        snapshot(0, false, false, true),
    ];
    assert_eq!(
        plan_reads(&entries),
        vec![
            ReadPlan {
                index: 2,
                spider_if_comic_missing: false
            },
            ReadPlan {
                index: 3,
                spider_if_comic_missing: true
            }
        ]
    );
    let observations = [
        observation(2, Some(comic(None)), None),
        observation(3, None, None),
    ];
    assert_eq!(plan_patches(&entries, &observations).unwrap(), [] as [_; 0]);
    assert_eq!(plan_reads(&[]), [] as [_; 0]);
    assert_eq!(plan_patches(&[], &[]).unwrap(), [] as [_; 0]);
}
#[test]
fn mismatched_counts_indices_and_priorities_are_rejected() {
    let entries = [snapshot(0, true, true, true)];
    let rejected = |entries: &[Snapshot], observations: &[Observation]| {
        assert_eq!(plan_patches(entries, observations), Err(InvalidInput));
    };
    rejected(&entries, &[]);
    rejected(
        &entries,
        &[observation(
            0,
            Some(comic(Some(vec!["secret".into()]))),
            Some(9),
        )],
    );
    rejected(&entries, &[observation(100, None, None)]);
    rejected(
        &entries,
        &[observation(0, None, None), observation(0, None, None)],
    );
    rejected(
        &[snapshot(2, true, true, true)],
        &[observation(0, None, Some(9))],
    );
}
#[test]
fn mixed_batch_reads_and_patches_only_changed_rows() {
    let entries = [
        snapshot(3, false, false, true),
        snapshot(0, false, false, true),
        snapshot(9, true, true, true),
        snapshot(4, false, true, true),
        snapshot(0, true, true, false),
    ];
    let reads = plan_reads(&entries);
    assert_eq!(
        reads,
        vec![
            ReadPlan {
                index: 1,
                spider_if_comic_missing: true
            },
            ReadPlan {
                index: 2,
                spider_if_comic_missing: false
            },
            ReadPlan {
                index: 3,
                spider_if_comic_missing: false
            },
        ]
    );
    let observations = [
        observation(1, None, Some(6)),
        observation(2, Some(comic(Some(vec!["a".into(), "a".into()]))), None),
        observation(3, Some(comic(None)), None),
    ];
    assert_eq!(
        plan_patches(&entries, &observations).unwrap(),
        vec![
            Patch {
                index: 1,
                pages: Some(6),
                update_tags: false,
                simple_tags: None,
                artists: None,
                persist_gallery: true,
                persist_artists: false,
            },
            Patch {
                index: 2,
                pages: Some(-7),
                update_tags: true,
                simple_tags: Some(vec!["group:g".into(), "artist:a".into()]),
                artists: Some(vec!["a".into(), "a".into()]),
                persist_gallery: true,
                persist_artists: true,
            },
        ]
    );
    let empty = [
        observation(1, None, None),
        observation(2, None, None),
        observation(3, None, None),
    ];
    assert_eq!(plan_patches(&entries, &empty).unwrap(), [] as [_; 0]);
}
