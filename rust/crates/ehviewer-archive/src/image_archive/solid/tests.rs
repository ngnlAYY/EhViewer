use std::sync::mpsc::{self, Receiver, Sender};

use super::super::Locator;
use super::*;

fn images(count: usize, size: u64) -> Vec<ImageEntry> {
    (0..count)
        .map(|index| ImageEntry {
            name: format!("{index}.png"),
            raw_name: Vec::new(),
            extension: "png",
            size,
            locator: Locator::SevenZip(index),
        })
        .collect()
}

/// What a decoder under test does, one step for each group it takes.
type Step = Box<dyn FnOnce(&Decoding) + Send>;

/// A decoder of one image of three bytes a group. It tells each group it takes,
/// then runs the step the test sends for it.
fn stepped(directory: &Path, count: usize) -> (Keeper, Receiver<usize>, Sender<Step>) {
    let (taken, groups) = mpsc::channel();
    let (steps, next) = mpsc::channel::<Step>();
    let keeper = start(
        Some(directory),
        &images(count, 3),
        (0..count).map(|slot| vec![slot]).collect(),
        move |group, decoding| {
            taken.send(group).unwrap();
            if let Ok(step) = next.recv() {
                step(decoding);
            }
        },
    )
    .unwrap();
    (keeper, groups, steps)
}

fn writes(slot: usize, bytes: &'static [u8]) -> Step {
    Box::new(move |decoding: &Decoding| {
        let (mut writer, ticket) = decoding.member(Some(slot));
        writer.write_all(bytes).unwrap();
        writer.flush().unwrap();
        decoding.keep(&ticket.unwrap());
    })
}

fn read(images: &KeptImages, index: usize) -> Option<Vec<u8>> {
    let mut output = Vec::new();
    let result = images.write_to(index, &mut output)?;
    assert_eq!(result.unwrap(), output.len() as u64);
    Some(output)
}

#[test]
fn an_image_is_readable_once_it_is_whole_and_the_watcher_hears_of_it() {
    let directory = tempfile::tempdir().unwrap();
    let (keeper, _groups, steps) = stepped(directory.path(), 2);
    let images = keeper.images();
    let (heard, watcher) = mpsc::channel();
    images.watch(move |slot| heard.send(slot).unwrap());
    assert!(images.is_pending(0) && images.is_pending(1));
    assert!(!images.is_pending(2));

    steps.send(writes(0, b"one")).unwrap();
    assert_eq!(watcher.recv().unwrap(), 0);
    assert!(!images.is_pending(0) && images.is_pending(1));
    assert_eq!(read(images, 0).unwrap(), b"one");
    // A member that ends short is given up with its group.
    steps.send(writes(1, b"tw")).unwrap();
    assert_eq!(watcher.recv().unwrap(), 1);
    assert!(read(images, 1).is_none());
    assert!(read(images, 2).is_none());
}

#[test]
fn a_member_takes_no_more_than_its_size_and_no_image_takes_any_amount() {
    let directory = tempfile::tempdir().unwrap();
    let (keeper, _groups, steps) = stepped(directory.path(), 1);
    steps
        .send(Box::new(|decoding: &Decoding| {
            let (mut dropped, ticket) = decoding.member(None);
            assert!(ticket.is_none());
            dropped.write_all(&[0; 100]).unwrap();
            let (mut writer, ticket) = decoding.member(Some(0));
            assert!(writer.write_all(b"four").is_err());
            writer.write_all(b"one").unwrap();
            let ticket = ticket.unwrap();
            decoding.keep(&ticket);
            // Neither is kept twice.
            decoding.keep(&ticket);
            assert!(decoding.member(Some(0)).1.is_none());
        }))
        .unwrap();
    assert_eq!(read(keeper.images(), 0).unwrap(), b"one");
}

#[test]
fn the_group_wanted_is_decoded_next() {
    let directory = tempfile::tempdir().unwrap();
    let (keeper, groups, steps) = stepped(directory.path(), 4);
    assert_eq!(groups.recv().unwrap(), 0);
    keeper.images().want(2);
    // No image of any group.
    keeper.images().want(7);
    steps.send(writes(0, b"one")).unwrap();
    assert_eq!(groups.recv().unwrap(), 2);
    // Reading a kept image again moves nothing.
    assert_eq!(read(keeper.images(), 0).unwrap(), b"one");
    steps.send(writes(2, b"six")).unwrap();
    assert_eq!(groups.recv().unwrap(), 3);
    steps.send(writes(3, b"ten")).unwrap();
    assert_eq!(groups.recv().unwrap(), 1);
    steps.send(writes(1, b"two")).unwrap();
    assert_eq!(read(keeper.images(), 1).unwrap(), b"two");
}

#[test]
fn a_stopped_decoder_gives_up_what_is_pending_and_can_write_no_more() {
    let directory = tempfile::tempdir().unwrap();
    let (keeper, groups, steps) = stepped(directory.path(), 2);
    let images = keeper.images().clone();
    assert_eq!(groups.recv().unwrap(), 0);
    drop(keeper);
    assert!(!images.is_pending(0) && !images.is_pending(1));
    assert!(read(&images, 0).is_none());
    let (failed, result) = mpsc::channel();
    steps
        .send(Box::new(move |decoding: &Decoding| {
            let (mut writer, _) = decoding.member(None);
            failed
                .send((
                    decoding.stop_flag().load(Ordering::SeqCst),
                    writer.write_all(b"one").is_err(),
                ))
                .unwrap();
        }))
        .unwrap();
    assert_eq!(result.recv().unwrap(), (true, true));
    // No group is taken after the stop.
    assert!(groups.recv().is_err());
}

#[test]
fn a_decoder_that_panics_leaves_nothing_waiting() {
    let directory = tempfile::tempdir().unwrap();
    let (keeper, _groups, steps) = stepped(directory.path(), 2);
    steps
        .send(Box::new(|_: &Decoding| panic!("the codec panics")))
        .unwrap();
    assert!(read(keeper.images(), 1).is_none());
    assert!(read(keeper.images(), 0).is_none());
}

#[test]
fn no_decoder_starts_without_a_place_for_the_images() {
    let directory = tempfile::tempdir().unwrap();
    let none = |_: usize, _: &Decoding| {};
    assert!(start(None, &images(1, 3), vec![vec![0]], none).is_none());
    assert!(start(Some(directory.path()), &images(1, 3), Vec::new(), none).is_none());
    let missing = directory.path().join("missing");
    assert!(start(Some(&missing), &images(1, 3), vec![vec![0]], none).is_none());
    // More than any spool file takes.
    let huge = images(9, 512 << 20);
    let group = (0..9).collect();
    assert!(start(Some(directory.path()), &huge, vec![group], none).is_none());
}
