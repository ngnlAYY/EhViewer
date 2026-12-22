use ehviewer_effects::request::Request;

use super::{Base, no_browser};
use crate::navigator::{Answer, Command, Context, EntryId, Target};
use crate::scope::Slot;
use crate::testing::{Host, settle};
use crate::view::Changes;

fn base(changes: &Changes) -> Base<u32> {
    Base::new(&Context {
        id: EntryId::new(1),
        env: Host::new(),
        changes: changes.clone(),
    })
}

#[tokio::test(start_paused = true)]
async fn commands_carry_fresh_tags_and_leave_once() {
    let changes = Changes::new();
    let mut base = base(&changes);
    base.bump();
    assert_eq!((changes.revision(), base.changes().revision()), (1, 1));
    let first = base.tag();
    let asked = base.ask(Request::MoveTaskToBack);
    assert_ne!(first, asked);
    base.navigate(Target::Settings);
    base.command(Command::Pop);
    assert_eq!(
        base.take_commands(),
        [
            Command::Platform {
                request: Request::MoveTaskToBack,
                tag: asked,
            },
            Command::Navigate {
                destination: Target::Settings,
                single_top: false,
            },
            Command::Pop,
        ]
    );
    assert_eq!(base.take_commands(), [] as [_; 0]);
}

#[tokio::test(start_paused = true)]
async fn a_slot_supersedes_and_detached_work_does_not() {
    let mut base = base(&Changes::new());
    let slot = Slot::default();
    base.spawn(&slot, async { 1 });
    base.spawn(&slot, async { 2 });
    base.detach(async { 3 });
    base.detach(async { 4 });
    settle().await;
    let mut messages: Vec<u32> = std::iter::from_fn(|| base.message()).collect();
    messages.sort_unstable();
    assert_eq!(messages, [2, 3, 4]);
    base.detach(async { 5 });
    settle().await;
    assert_eq!(base.finish(), [5]);
}

#[test]
fn only_a_link_nothing_takes_asks_for_a_browser() {
    use ehviewer_effects::port::Error;
    use ehviewer_i18n::Str;

    let failure = no_browser(&Answer::Failed(Error::NoHandler)).unwrap();
    assert_eq!(failure.key(), Some(Str::NoBrowserInstalled));
    assert_eq!(no_browser(&Answer::Done), None);
    assert_eq!(no_browser(&Answer::Failed(Error::Denied)), None);
}
