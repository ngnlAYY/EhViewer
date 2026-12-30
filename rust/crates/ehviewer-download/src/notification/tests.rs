use ehviewer_domain::download::DownloadState;
use ehviewer_spider::Fatal;

use super::{
    Action, CHANNEL, Category, Icon, Importance, Intent, Notifier, Operation, POST_INTERVAL,
    Progress, Slot, Style, Text,
};
use crate::event::Event;
use crate::item::Item;
use crate::testing::summary;

fn item(gid: i64, title: &str, state: DownloadState) -> Item {
    let mut item = Item::new(&summary(gid, title), format!("{gid}"), None, 0);
    item.state = state;
    item
}

fn last(operations: &[Operation]) -> &super::Notification {
    match operations.last() {
        Some(Operation::Notify(notification) | Operation::Foreground(notification)) => notification,
        other => panic!("{other:?}"),
    }
}

#[test]
fn the_channel_and_slots_are_fixed() {
    assert_eq!(CHANNEL.id_suffix, "download");
    assert_eq!(CHANNEL.importance, Importance::Low);
    assert_eq!(CHANNEL.name, Text::DownloadService);
    assert_eq!(
        [Slot::Downloading, Slot::Downloaded, Slot::Fatal].map(Slot::id),
        [1, 2, 3]
    );
    assert_eq!(POST_INTERVAL.as_secs(), 1);
}

#[test]
fn the_service_starts_in_the_foreground_with_its_own_name() {
    let mut notifier = Notifier::default();
    let Operation::Foreground(notification) = notifier.created() else {
        panic!("not a foreground operation");
    };
    assert_eq!(notification.title, Some(Text::DownloadService));
    assert_eq!(notification.text, None);
    assert_eq!(
        notification.progress,
        Some(Progress {
            max: 0,
            current: 0,
            indeterminate: true
        })
    );
    assert!(notification.ongoing && !notification.auto_cancel && !notification.show_time);
    assert_eq!(notification.category, Category::Progress);
    assert_eq!(notification.icon, Icon::Downloading);
    assert_eq!(
        notification.actions,
        [Action {
            text: Text::StopAll,
            intent: Intent::StopAll
        }]
    );
}

#[test]
fn a_started_download_names_itself_and_opens_its_screen() {
    let mut notifier = Notifier::new();
    let started = item(7, "Seven", DownloadState::Downloading);
    let operations = notifier.handle(&Event::Started(started.into()), false);
    let notification = last(&operations);
    assert!(matches!(operations[0], Operation::Foreground(_)));
    assert_eq!(notification.title, Some(Text::Verbatim("Seven".to_owned())));
    assert_eq!(notification.sub_text, None);
    assert_eq!(
        notification.content,
        Some(Intent::OpenDownloads { clear: false })
    );
    assert!(
        notification
            .progress
            .is_some_and(|progress| progress.indeterminate)
    );
}

#[test]
fn progress_shows_speed_remaining_time_and_pages() {
    let mut notifier = Notifier::new();
    let mut running = item(7, "Seven", DownloadState::Downloading);
    running.gallery.title_jpn = Some("七".to_owned());
    running.speed = -1;
    running.remaining = -1;
    running.finished = -1;
    running.total = -1;
    let operations = notifier.handle(&Event::Progress(running.clone().into()), true);
    let notification = last(&operations);
    assert_eq!(notification.title, Some(Text::Verbatim("七".to_owned())));
    assert_eq!(
        notification.text,
        Some(Text::Speed {
            bytes_per_second: 0
        })
    );
    assert_eq!(
        notification.style,
        Style::BigText(Text::Speed {
            bytes_per_second: 0
        })
    );
    assert_eq!(notification.sub_text, None);

    running.speed = 2048;
    running.remaining = 5000;
    running.finished = 1;
    running.total = 3;
    let operations = notifier.handle(&Event::Progress(running.into()), false);
    let notification = last(&operations);
    assert_eq!(
        notification.text,
        Some(Text::SpeedRemaining {
            bytes_per_second: 2048,
            remaining_milliseconds: 5000
        })
    );
    assert_eq!(notification.sub_text.as_deref(), Some("1/3"));
    assert_eq!(
        notification.progress,
        Some(Progress {
            max: 3,
            current: 1,
            indeterminate: false
        })
    );
}

#[test]
fn a_cancelled_download_removes_the_progress_notification() {
    let mut notifier = Notifier::new();
    let stopped = item(7, "Seven", DownloadState::None);
    assert_eq!(
        notifier.handle(&Event::Cancelled(stopped.clone().into()), false),
        [Operation::Cancel(Slot::Downloading)]
    );
    assert_eq!(
        notifier.handle(&Event::Changed(stopped.clone().into()), false),
        [] as [_; 0]
    );
    assert_eq!(
        notifier.handle(&Event::Removed(stopped.into()), false),
        [] as [_; 0]
    );
}

#[test]
fn one_finished_download_is_a_line_and_one_failed_download_too() {
    let mut notifier = Notifier::new();
    let operations = notifier.handle(
        &Event::Finished(item(2, "Two", DownloadState::Finished).into()),
        false,
    );
    assert_eq!(operations[0], Operation::Cancel(Slot::Downloading));
    let done = last(&operations);
    assert_eq!(done.slot, Slot::Downloaded);
    assert_eq!(done.text, Some(Text::LineSucceeded("Two".to_owned())));
    assert_eq!(done.style, Style::Plain);
    assert_eq!(done.number, Some(1));
    assert_eq!(done.delete, Some(Intent::Clear));
    assert_eq!(done.content, Some(Intent::OpenDownloads { clear: true }));
    assert!(done.show_time && done.auto_cancel && !done.ongoing);

    notifier.clear();
    assert_eq!(notifier.summary().downloaded(), 0);
    let operations = notifier.handle(
        &Event::Finished(item(3, "Three", DownloadState::Failed).into()),
        false,
    );
    assert_eq!(
        last(&operations).text,
        Some(Text::LineFailed("Three".to_owned()))
    );
}

#[test]
fn several_ended_downloads_are_counted_and_listed_by_gallery() {
    let mut notifier = Notifier::new();
    notifier.handle(
        &Event::Finished(item(5, "Five", DownloadState::Finished).into()),
        false,
    );
    let operations = notifier.handle(
        &Event::Finished(item(2, "Two", DownloadState::Finished).into()),
        false,
    );
    let done = last(&operations);
    assert_eq!(done.text, Some(Text::AllSucceeded(2)));
    assert_eq!(
        done.style,
        Style::Inbox {
            title: Text::DownloadsDone,
            lines: vec![
                Text::LineSucceeded("Two".to_owned()),
                Text::LineSucceeded("Five".to_owned()),
            ],
        }
    );

    let operations = notifier.handle(
        &Event::Finished(item(9, "Nine", DownloadState::Failed).into()),
        false,
    );
    let done = last(&operations);
    assert_eq!(
        done.text,
        Some(Text::Mixed {
            finished: 2,
            failed: 1
        })
    );
    assert_eq!(done.number, Some(3));

    // A retry that ends differently replaces the earlier end.
    let operations = notifier.handle(
        &Event::Finished(item(9, "Nine", DownloadState::Finished).into()),
        false,
    );
    assert_eq!(last(&operations).text, Some(Text::AllSucceeded(3)));
    assert_eq!(
        (notifier.summary().finished(), notifier.summary().failed()),
        (3, 0)
    );
    notifier.handle(
        &Event::Finished(item(2, "Two", DownloadState::Failed).into()),
        false,
    );
    let operations = notifier.handle(
        &Event::Finished(item(5, "Five", DownloadState::Failed).into()),
        false,
    );
    assert_eq!(
        last(&operations).text,
        Some(Text::Mixed {
            finished: 1,
            failed: 2
        })
    );

    let mut failures = Notifier::new();
    failures.handle(
        &Event::Finished(item(1, "One", DownloadState::Failed).into()),
        false,
    );
    let operations = failures.handle(
        &Event::Finished(item(2, "Two", DownloadState::Failed).into()),
        false,
    );
    assert_eq!(last(&operations).text, Some(Text::AllFailed(2)));
}

#[test]
fn a_fatal_failure_explains_itself() {
    let mut notifier = Notifier::new();
    let cases = [
        (
            Fatal::IpBanned("banned until".to_owned()),
            Text::IpBanned,
            Text::Verbatim("banned until".to_owned()),
        ),
        (
            Fatal::InsufficientGp,
            Text::InsufficientFunds,
            Text::InsufficientGp,
        ),
        (
            Fatal::IpBanned("IP banned".to_owned()),
            Text::IpBanned,
            Text::IpBanned,
        ),
        (
            Fatal::QuotaExceeded,
            Text::QuotaExceeded,
            Text::QuotaExceededText,
        ),
    ];
    for (fatal, title, text) in cases {
        let operations = notifier.handle(&Event::Fatal(fatal), false);
        let notification = last(&operations);
        assert!(matches!(operations[0], Operation::Notify(_)));
        assert_eq!(notification.slot, Slot::Fatal);
        assert_eq!(notification.title, Some(title));
        assert_eq!(notification.text, Some(text.clone()));
        assert_eq!(notification.style, Style::BigText(text));
        assert!(notification.show_time && notification.auto_cancel);
        assert_eq!(notification.category, Category::Error);
        assert_eq!(notification.icon, Icon::Warning);
    }
}

#[test]
fn a_new_download_and_a_new_service_drop_the_expanded_speed() {
    let mut notifier = Notifier::new();
    let running = item(7, "Seven", DownloadState::Downloading);
    notifier.handle(&Event::Progress(running.clone().into()), false);
    let operations = notifier.handle(&Event::Started(running.clone().into()), false);
    assert_eq!(last(&operations).style, Style::Plain);
    notifier.handle(&Event::Progress(running.into()), false);
    let created = notifier.created();
    assert_eq!(last(std::slice::from_ref(&created)).style, Style::Plain);
}

#[test]
fn the_list_of_ended_downloads_is_bounded_and_counts_them_all() {
    let mut notifier = Notifier::new();
    let mut operations = Vec::new();
    for gid in 1..=30 {
        operations = notifier.handle(
            &Event::Finished(item(gid, "Title", DownloadState::Finished).into()),
            false,
        );
    }
    let done = last(&operations);
    assert_eq!(done.number, Some(30));
    assert_eq!(done.text, Some(Text::AllSucceeded(30)));
    assert!(matches!(&done.style, Style::Inbox { lines, .. } if lines.len() == 25));
}
