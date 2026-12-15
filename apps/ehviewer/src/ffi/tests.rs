use std::sync::mpsc::{Receiver, Sender, channel};
use std::time::Duration;

use ehviewer_domain::screen::shell::destination::DrawerItem;

use super::{DrawerDestination, Phase, Shell, ShellListener};

/// Counts the notifications through a channel.
struct Changes(Sender<()>);

impl ShellListener for Changes {
    fn changed(&self) {
        self.0.send(()).unwrap();
    }
}

fn tags(tags: &[&str]) -> Vec<String> {
    tags.iter().map(|tag| (*tag).to_owned()).collect()
}

fn started(
    locales: &[&str],
    launch: impl FnOnce() -> Result<(), String> + Send + 'static,
) -> (std::sync::Arc<Shell>, Receiver<()>) {
    let (sender, receiver) = channel();
    let shell = Shell::with_launcher(tags(locales), Box::new(Changes(sender)), launch);
    (shell, receiver)
}

fn wait(changes: &Receiver<()>) {
    changes.recv_timeout(Duration::from_secs(10)).unwrap();
}

#[test]
fn the_drawer_lists_the_destinations_in_the_base_locale() {
    let (shell, changes) = started(&[], || Ok(()));
    wait(&changes);
    let snapshot = shell.snapshot();
    assert_eq!(snapshot.locale, "en-US");
    let labels: Vec<_> = snapshot.drawer.iter().map(|e| e.label.as_str()).collect();
    assert_eq!(
        labels,
        [
            "Homepage",
            "Subscription",
            "What's hot",
            "Toplist",
            "Favourite",
            "History",
            "Downloads",
            "Settings"
        ]
    );
    assert_eq!(snapshot.drawer[0].destination, DrawerDestination::HomePage);
    assert_eq!(snapshot.selected, DrawerDestination::HomePage);
}

#[test]
fn the_labels_follow_the_device_locale() {
    let (shell, changes) = started(&["zh-Hans-CN"], || Ok(()));
    wait(&changes);
    let snapshot = shell.snapshot();
    assert_eq!(snapshot.locale, "zh-CN");
    assert_eq!(snapshot.drawer[0].label, "主页");
    shell.set_locales(tags(&["de-DE"]));
    wait(&changes);
    assert_eq!(shell.snapshot().locale, "de");
    assert_eq!(shell.snapshot().drawer[0].label, "Startseite");
}

#[test]
fn the_phase_follows_the_start() {
    let (release, wait_for_release) = channel::<()>();
    let (shell, changes) = started(&[], move || {
        wait_for_release.recv().unwrap();
        Ok(())
    });
    assert_eq!(shell.snapshot().phase, Phase::Starting);
    release.send(()).unwrap();
    wait(&changes);
    assert_eq!(shell.snapshot().phase, Phase::Ready);
}

#[test]
fn a_failed_start_carries_its_message() {
    let (shell, changes) = started(&[], || Err("no platform".to_owned()));
    wait(&changes);
    assert_eq!(
        shell.snapshot().phase,
        Phase::Failed {
            message: "no platform".to_owned()
        }
    );
}

#[test]
fn selecting_changes_the_snapshot_and_notifies() {
    let (shell, changes) = started(&[], || Ok(()));
    wait(&changes);
    shell.select(DrawerDestination::Downloads);
    wait(&changes);
    assert_eq!(shell.snapshot().selected, DrawerDestination::Downloads);
}

#[test]
fn a_host_without_a_platform_fails_to_start() {
    let (sender, changes) = channel();
    let shell = Shell::start(Vec::new(), Box::new(Changes(sender)));
    wait(&changes);
    assert!(matches!(shell.snapshot().phase, Phase::Failed { .. }));
}

#[test]
fn every_drawer_item_has_its_destination() {
    for item in DrawerItem::ALL {
        let destination = DrawerDestination::from(item);
        assert_eq!(DrawerItem::from(destination), item);
    }
}
