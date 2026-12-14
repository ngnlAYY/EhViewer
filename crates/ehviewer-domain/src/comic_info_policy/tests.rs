use super::*;

fn observations() -> Vec<Metadata> {
    let mut values = vec![Metadata::Unread, Metadata::Missing];
    values.extend([i32::MIN, -1, 0, 1, 2, i32::MAX].map(|pages| Metadata::Present { pages }));
    values
}

#[test]
fn preparation_covers_presence_page_and_detail_branches() {
    for pages in [i32::MIN, -1, 0, 1, 2, i32::MAX] {
        for has_directory in [false, true] {
            for detailed_gallery in [false, true] {
                for metadata in observations() {
                    let result = prepare(has_directory, detailed_gallery, pages, metadata);
                    if pages <= 0 {
                        assert_eq!(result, Err(Error::InvalidPages));
                        continue;
                    }
                    if !has_directory {
                        assert_eq!(result, Err(Error::MissingDirectory));
                        continue;
                    }
                    let expected = match metadata {
                        Metadata::Unread => step(Action::ReadMetadata, None, FetchMode::None),
                        Metadata::Missing => step(
                            Action::Create,
                            Some(pages),
                            if detailed_gallery {
                                FetchMode::None
                            } else {
                                FetchMode::Continue
                            },
                        ),
                        Metadata::Present { pages: stored } => step(
                            if stored == pages {
                                Action::Keep
                            } else {
                                Action::Rewrite
                            },
                            Some(pages),
                            FetchMode::None,
                        ),
                    };
                    assert_eq!(result, Ok(expected));
                }
            }
        }
    }
}

#[test]
fn export_prefers_gallery_pages_and_only_reads_xml_when_needed() {
    for gallery_pages in [i32::MIN, -1, 0, 1, 2, i32::MAX] {
        for has_directory in [false, true] {
            for metadata in observations() {
                let result = resolve_export(has_directory, gallery_pages, metadata);
                let expected = if gallery_pages > 0 {
                    Ok(step(
                        Action::ResolvePages,
                        Some(gallery_pages),
                        FetchMode::None,
                    ))
                } else if !has_directory {
                    Err(Error::InvalidPages)
                } else if metadata == Metadata::Unread {
                    Ok(step(Action::ReadMetadata, None, FetchMode::None))
                } else if let Metadata::Present { pages } = metadata
                    && pages > 0
                {
                    Ok(step(Action::ResolvePages, Some(pages), FetchMode::None))
                } else {
                    Err(Error::InvalidPages)
                };
                assert_eq!(result, expected);
            }
        }
    }
}

#[test]
fn direct_write_follows_refresh_failure_policy() {
    for has_directory in [false, true] {
        for detailed_gallery in [false, true] {
            for fetch_metadata in [false, true] {
                assert_eq!(
                    write(has_directory, detailed_gallery, fetch_metadata),
                    step(
                        if has_directory {
                            Action::Create
                        } else {
                            Action::Skip
                        },
                        None,
                        if has_directory && !detailed_gallery && fetch_metadata {
                            FetchMode::Propagate
                        } else {
                            FetchMode::None
                        }
                    )
                );
            }
        }
    }
}

#[test]
fn archive_preparation_plans_match_each_metadata_state() {
    let prepare = |detailed_gallery, metadata| prepare(true, detailed_gallery, 2, metadata);
    assert_eq!(
        prepare(false, Metadata::Unread),
        Ok(step(Action::ReadMetadata, None, FetchMode::None))
    );
    assert_eq!(
        prepare(false, Metadata::Missing),
        Ok(step(Action::Create, Some(2), FetchMode::Continue))
    );
    assert_eq!(
        prepare(true, Metadata::Missing),
        Ok(step(Action::Create, Some(2), FetchMode::None))
    );
    assert_eq!(
        prepare(false, Metadata::Present { pages: 1 }),
        Ok(step(Action::Rewrite, Some(2), FetchMode::None))
    );
    assert_eq!(
        prepare(false, Metadata::Present { pages: 2 }),
        Ok(step(Action::Keep, Some(2), FetchMode::None))
    );
}

#[test]
fn errors_describe_the_missing_input() {
    assert_eq!(
        Error::InvalidPages.to_string(),
        "Archive expected page count must be positive"
    );
    assert_eq!(
        Error::MissingDirectory.to_string(),
        "Required value was null."
    );
}
