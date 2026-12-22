//! The lifetime of the service and the commands that reach it.

use std::collections::VecDeque;
use std::future::Future;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use ehviewer_download::service::{Command, Keep, Step};
use ehviewer_download::{Error, Event};
use ehviewer_locks::Locked;
use tokio::runtime::Handle;
use tokio::sync::mpsc::UnboundedReceiver;
use tokio::sync::oneshot;
use tokio::task::JoinHandle;
use tokio::time::Instant;

use super::adapter::{Adapter, Platform};
use super::intent::Request;

/// What the controller needs of the download service.
pub trait Downloads: Send + Sync + 'static {
    /// The step of the service starting.
    fn created(&self) -> Step;
    /// The events from now on.
    fn subscribe(&self) -> UnboundedReceiver<Event>;
    /// The step an event asks for.
    fn on_event(&self, event: &Event) -> Step;
    /// Runs a command and says whether to stay alive.
    fn handle(&self, command: Command) -> impl Future<Output = Result<Keep, Error>> + Send;
    /// Whether to stay alive now.
    fn keep(&self) -> Keep;
}

/// A command on its way through the service.
struct Queued {
    command: Command,
    /// Who waits for its outcome, when someone does.
    reply: Option<oneshot::Sender<Result<(), Error>>>,
}

impl From<Command> for Queued {
    fn from(command: Command) -> Self {
        Self {
            command,
            reply: None,
        }
    }
}

/// The commands that have not finished.
#[derive(Default)]
struct Pending {
    /// Sent by [`Controller::start`] and not yet taken by an intent.
    queue: VecDeque<Queued>,
    /// The intents whose commands run.
    running: usize,
}

impl Pending {
    fn is_empty(&self) -> bool {
        self.queue.is_empty() && self.running == 0
    }
}

/// The tasks of one run of the service.
struct Run<P> {
    adapter: Arc<Adapter<P>>,
    tasks: [JoinHandle<()>; 2],
}

/// The Android download service as the application sees it.
///
/// The screens start downloads through [`Controller::start`]; the platform
/// reports the service lifetime through [`Controller::on_create`],
/// [`Controller::on_command`] and [`Controller::on_destroy`]. One run of the
/// service follows the events of the download service, applies each step to
/// the [`Adapter`] and ends when the download service has nothing to run and
/// no command is on its way.
pub struct Controller<P, D> {
    platform: Arc<P>,
    downloads: Arc<D>,
    runtime: Handle,
    origin: Instant,
    pending: Mutex<Pending>,
    /// Held by the intent whose commands run, so that no command of a later
    /// one comes between them.
    turn: tokio::sync::Mutex<()>,
    run: Mutex<Option<Run<P>>>,
}

impl<P: Platform, D: Downloads> Controller<P, D> {
    /// A controller whose tasks run on `runtime`.
    #[must_use]
    pub fn new(platform: Arc<P>, downloads: Arc<D>, runtime: Handle) -> Arc<Self> {
        Arc::new(Self {
            platform,
            downloads,
            runtime,
            origin: Instant::now(),
            pending: Mutex::new(Pending::default()),
            turn: tokio::sync::Mutex::new(()),
            run: Mutex::new(None),
        })
    }

    /// Queues `command` and starts the service in the foreground; the
    /// service runs the queued commands in order. The returned channel gives
    /// the outcome of the command and may be dropped. When the service cannot
    /// start, the command runs at once without it.
    pub fn start(&self, command: Command) -> oneshot::Receiver<Result<(), Error>> {
        let (reply, outcome) = oneshot::channel();
        let queued = Queued {
            command,
            reply: Some(reply),
        };
        // Held over the start so that the intent finds the command and no
        // stop decision falls between the two.
        let mut pending = self.pending.locked();
        if self.platform.start_service(Request::Queued) {
            pending.queue.push_back(queued);
        } else {
            drop(pending);
            let downloads = Arc::clone(&self.downloads);
            self.runtime
                .spawn(async move { execute(downloads.as_ref(), queued).await });
        }
        outcome
    }

    /// Forgets the ended downloads the service's notification counts, as the
    /// tap on that notification asks; the service does not start for it.
    pub fn clear(self: &Arc<Self>) {
        let controller = Arc::clone(self);
        self.runtime.spawn(async move {
            if let Err(error) = controller.downloads.handle(Command::Clear).await {
                log::error!("download command: {error}");
            }
        });
    }

    /// The platform the controller drives.
    #[must_use]
    pub fn platform(&self) -> &Arc<P> {
        &self.platform
    }

    fn now(&self) -> Duration {
        self.origin.elapsed()
    }

    /// The service was created: creates the channel, shows the foreground
    /// notification and follows the events.
    pub fn on_create(self: &Arc<Self>) {
        let adapter = Arc::new(Adapter::new(Arc::clone(&self.platform)));
        adapter.create_channel();
        adapter.apply(&self.downloads.created(), self.now());
        let events = self.downloads.subscribe();
        let tasks = [
            self.runtime
                .spawn(Self::follow(Arc::clone(self), Arc::clone(&adapter), events)),
            self.runtime
                .spawn(Self::post_waiting(Arc::clone(self), Arc::clone(&adapter))),
        ];
        let previous = self.run.locked().replace(Run { adapter, tasks });
        if let Some(previous) = previous {
            Self::end(&previous);
        }
    }

    async fn follow(
        controller: Arc<Self>,
        adapter: Arc<Adapter<P>>,
        mut events: UnboundedReceiver<Event>,
    ) {
        while let Some(event) = events.recv().await {
            let mut step = controller.downloads.on_event(&event);
            let pending = controller.pending.locked();
            if !pending.is_empty() {
                step.keep = Keep::Hold;
            }
            adapter.apply(&step, controller.now());
        }
    }

    async fn post_waiting(controller: Arc<Self>, adapter: Arc<Adapter<P>>) {
        while !adapter.is_closed() {
            match adapter.next_due(controller.now()) {
                Some(wait) => {
                    let _ = tokio::time::timeout(wait, adapter.changed()).await;
                }
                None => adapter.changed().await,
            }
            adapter.flush(controller.now());
        }
    }

    /// The service received an intent. `request` is what its action asks for,
    /// `None` for an intent without an action or with an unknown one. The commands
    /// run in the background; afterwards the service stops when the downloads
    /// are idle and no other command is on its way.
    pub fn on_command(self: &Arc<Self>, request: Option<Request>) {
        let Some(adapter) = self
            .run
            .locked()
            .as_ref()
            .map(|run| Arc::clone(&run.adapter))
        else {
            return;
        };
        self.pending.locked().running += 1;
        let controller = Arc::clone(self);
        self.runtime.spawn(async move {
            {
                let _turn = controller.turn.lock().await;
                let commands = request.map_or_else(Vec::new, |request| {
                    request.commands(&mut controller.pending.locked().queue)
                });
                for queued in commands {
                    execute(controller.downloads.as_ref(), queued).await;
                }
            }
            let mut pending = controller.pending.locked();
            pending.running -= 1;
            let keep = if pending.is_empty() {
                controller.downloads.keep()
            } else {
                Keep::Hold
            };
            adapter.apply_keep(keep);
        });
    }

    /// The service was destroyed: stops following and posts what waits.
    pub fn on_destroy(&self) {
        let run = self.run.locked().take();
        if let Some(run) = run {
            Self::end(&run);
        }
    }

    fn end(run: &Run<P>) {
        for task in &run.tasks {
            task.abort();
        }
        run.adapter.close();
    }
}

/// Runs one command, logs its failure and answers who waits for it.
async fn execute<D: Downloads>(downloads: &D, queued: Queued) {
    let outcome = downloads.handle(queued.command).await.map(drop);
    if let Err(error) = &outcome {
        log::error!("download command: {error}");
    }
    if let Some(reply) = queued.reply {
        // Nobody waits for the commands of shortcuts.
        let _ = reply.send(outcome);
    }
}
