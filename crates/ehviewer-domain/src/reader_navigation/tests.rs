use super::*;

#[test]
fn entry_reads_progress_only_for_the_unset_gallery_page() {
    for page in [-1, 0, 8] {
        for archive in [false, true] {
            assert_eq!(
                gallery_entry(page, archive),
                Entry {
                    reads_progress: page == -1,
                    source: if archive {
                        Source::Archive
                    } else {
                        Source::Pages
                    },
                }
            );
        }
    }
    assert_eq!(
        archive_entry(),
        Entry {
            reads_progress: false,
            source: Source::Archive
        }
    );
    assert_eq!(
        directory_entry(),
        Entry {
            reads_progress: false,
            source: Source::Directory
        }
    );
}

#[test]
fn mode_follows_preference_then_webtoon_tags() {
    let named = [
        Mode::LeftToRight,
        Mode::RightToLeft,
        Mode::Vertical,
        Mode::Webtoon,
        Mode::ContinuousVertical,
    ];
    for preference in [-1, 0, 1, 2, 3, 4, 5, 6, i32::MAX] {
        for tags in [
            &[][..],
            &[""],
            &["webtoon"],
            &["other:webtoon"],
            &["notwebtoon"],
            &["Webtoon"],
            &["webtoon "],
            &["x", "language:webtoon"],
        ] {
            let webtoon = tags.iter().any(|tag| tag.ends_with("webtoon"));
            let expected = if (1..=5).contains(&preference) {
                named[usize::try_from(preference - 1).unwrap()]
            } else if webtoon {
                Mode::Webtoon
            } else {
                Mode::RightToLeft
            };
            let mode = mode(preference, tags);
            assert_eq!(mode, expected);
            let number = named.iter().position(|m| *m == mode).unwrap() + 1;
            assert_eq!(mode.is_vertical(), number >= 3);
            assert_eq!(mode.is_continuous(), number >= 4);
            assert_eq!(mode.is_right_to_left(), number == 2);
        }
    }
}

#[test]
fn layout_preference_defaults_by_orientation() {
    let named = [
        Layout::LShaped,
        Layout::Kindlish,
        Layout::Edge,
        Layout::RightAndLeft,
        Layout::Disabled,
    ];
    for value in -1..=6 {
        for vertical in [false, true] {
            let expected = if (1..=5).contains(&value) {
                named[usize::try_from(value - 1).unwrap()]
            } else if vertical {
                Layout::LShaped
            } else {
                Layout::RightAndLeft
            };
            assert_eq!(Layout::from_preference(value, vertical), expected);
        }
    }
}

#[test]
#[allow(
    clippy::case_sensitive_file_extension_comparisons,
    reason = "the suffix rule is case-sensitive"
)]
fn archive_sorting_depends_on_info_and_the_zip_suffix() {
    for info in [false, true] {
        for name in ["a.zip", "a.ZIP", "a.cbz", "x.zip ", ""] {
            assert_eq!(sorts_archive(info, name), !info || name.ends_with(".zip"));
        }
    }
}

#[test]
fn pager_direction_ignores_rtl_when_vertical() {
    for rtl in [false, true] {
        for system in [false, true] {
            for vertical in [false, true] {
                assert_eq!(
                    pager_direction(rtl, system, vertical),
                    PagerDirection {
                        rtl: !vertical && rtl,
                        reverse_layout: !vertical && rtl != system,
                    }
                );
            }
        }
    }
}

fn rect(left: f32, top: f32, right: f32, bottom: f32) -> Rect {
    Rect {
        left,
        top,
        right,
        bottom,
    }
}

#[test]
fn regions_mirror_with_ieee_single_precision_and_hit_in_order() {
    let layouts = [
        Layout::LShaped,
        Layout::Kindlish,
        Layout::Edge,
        Layout::RightAndLeft,
        Layout::Disabled,
    ];
    for layout in layouts {
        let base = regions(layout, false, false);
        for invert_x in [false, true] {
            for invert_y in [false, true] {
                let mirrored = regions(layout, invert_x, invert_y);
                assert_eq!(mirrored.len(), base.len());
                for (m, b) in mirrored.iter().zip(&base) {
                    assert_eq!(m.zone, b.zone);
                    let (left, right) = if invert_x {
                        (1.0 - b.rect.right, 1.0 - b.rect.left)
                    } else {
                        (b.rect.left, b.rect.right)
                    };
                    let (top, bottom) = if invert_y {
                        (1.0 - b.rect.bottom, 1.0 - b.rect.top)
                    } else {
                        (b.rect.top, b.rect.bottom)
                    };
                    assert_eq!(m.rect, rect(left, top, right, bottom));
                }
                for x in [f32::NAN, f32::INFINITY, -1.0, 0.0, 0.33, 0.66, 1.0] {
                    for y in [-1.0, 0.0, 0.33, 0.66, 1.0, f32::NAN] {
                        let expected = mirrored
                            .iter()
                            .find(|r| {
                                x >= r.rect.left
                                    && x < r.rect.right
                                    && y >= r.rect.top
                                    && y < r.rect.bottom
                            })
                            .map(|r| r.zone);
                        let result = tap(x, y, &mirrored, false, true).unwrap();
                        assert_eq!(result.step.is_some(), expected.is_some());
                    }
                }
            }
        }
    }
    let overlap = [
        Region {
            zone: Zone::Previous,
            rect: rect(0.0, 0.0, 1.0, 1.0),
        },
        Region {
            zone: Zone::Next,
            rect: rect(0.0, 0.0, 1.0, 1.0),
        },
    ];
    assert_eq!(
        tap(0.5, 0.5, &overlap, false, true).unwrap().step,
        Some(Step::Previous)
    );
}

#[test]
fn tap_keeps_rtl_and_webtoon_distinct() {
    let zones = [Zone::Previous, Zone::Next, Zone::Left, Zone::Right];
    let outside = tap(0.5, 0.5, &[], false, false).unwrap();
    assert_eq!(
        outside,
        Tap {
            step: None,
            pan: None
        }
    );
    for zone in zones {
        for rtl in [false, true] {
            for webtoon in [false, true] {
                let region = [Region {
                    zone,
                    rect: rect(0.0, 0.0, 1.0, 1.0),
                }];
                let expected = if webtoon {
                    Tap {
                        step: Some(if matches!(zone, Zone::Next | Zone::Right) {
                            Step::Next
                        } else {
                            Step::Previous
                        }),
                        pan: None,
                    }
                } else {
                    let (step, pan) = match zone {
                        Zone::Previous => {
                            (Step::Previous, if rtl { Side::Left } else { Side::Right })
                        }
                        Zone::Next => (Step::Next, if rtl { Side::Right } else { Side::Left }),
                        Zone::Left => (if rtl { Step::Next } else { Step::Previous }, Side::Right),
                        Zone::Right => (if rtl { Step::Previous } else { Step::Next }, Side::Left),
                    };
                    Tap {
                        step: Some(step),
                        pan: Some(pan),
                    }
                };
                assert_eq!(tap(0.5, 0.5, &region, rtl, webtoon).unwrap(), expected);
            }
        }
    }
}

#[test]
fn tap_rejects_regions_that_are_not_finite() {
    for bad in [f32::NAN, f32::INFINITY, f32::NEG_INFINITY] {
        let regions = [
            Region {
                zone: Zone::Next,
                rect: rect(0.0, 0.0, 1.0, 1.0),
            },
            Region {
                zone: Zone::Next,
                rect: rect(0.0, 0.0, bad, 1.0),
            },
        ];
        assert_eq!(tap(0.5, 0.5, &regions, false, false), Err(InvalidInput));
    }
}

#[test]
fn pan_needs_more_than_one_unit_remaining() {
    assert!(!pans(None));
    for (remaining, expected) in [
        (-1.0, false),
        (1.0, false),
        (f32::from_bits(1.0_f32.to_bits() + 1), true),
        (f32::NAN, false),
        (f32::INFINITY, true),
    ] {
        assert_eq!(pans(Some(remaining)), expected);
    }
}

#[test]
fn keys_step_on_press_and_volume_keys_follow_settings() {
    let keys = [
        Key::Other,
        Key::Up,
        Key::Down,
        Key::VolumeUp,
        Key::VolumeDown,
    ];
    for key in keys {
        for down in [false, true] {
            for volume in [false, true] {
                for inverted in [false, true] {
                    let expected = if down {
                        match key {
                            Key::Up => Some(Step::Previous),
                            Key::Down => Some(Step::Next),
                            Key::VolumeUp if volume => {
                                Some(if inverted { Step::Next } else { Step::Previous })
                            }
                            Key::VolumeDown if volume => {
                                Some(if inverted { Step::Previous } else { Step::Next })
                            }
                            _ => None,
                        }
                    } else {
                        None
                    };
                    assert_eq!(key_step(key, down, volume, inverted), expected);
                }
            }
        }
    }
}

#[test]
fn page_target_stops_at_the_ends_and_wraps_at_integer_limits() {
    for current in [i32::MIN, -1, 0, 1, 8, i32::MAX] {
        for count in [0, 1, 9, i32::MAX] {
            let back = current.wrapping_sub(1);
            assert_eq!(
                page_target(current, count, Step::Previous),
                (back >= 0).then_some(back)
            );
            let forward = current.wrapping_add(1);
            assert_eq!(
                page_target(current, count, Step::Next),
                (forward < count).then_some(forward)
            );
        }
    }
}

#[test]
fn double_tap_resets_a_zoomed_page_and_zooms_a_fitted_one() {
    for enabled in [false, true] {
        assert_eq!(double_tap(enabled, None), DoubleTap::Ignore);
        for fraction in [
            f32::NAN,
            -1.0,
            0.05,
            f32::from_bits(0.05_f32.to_bits() + 1),
            f32::INFINITY,
        ] {
            let expected = if !enabled {
                DoubleTap::Ignore
            } else if fraction > 0.05 {
                DoubleTap::ResetZoom
            } else {
                DoubleTap::ZoomIn
            };
            assert_eq!(double_tap(enabled, Some(fraction)), expected);
        }
    }
}
