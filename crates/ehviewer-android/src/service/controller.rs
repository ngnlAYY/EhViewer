//! The lifetime of the service and the commands that reach it.

use std::collections::VecDeque;
use std::future::Future;
use std::sync::{Arc, Mutex, MutexGuard, PoisonError};
use std::time::Duration;

use ehviewer_download::service::{Command, Keep, Step};
use ehviewer_download::{Error, Event};
use tokio::runtime::Handle;
use tokio::sync::mpsc::UnboundedReceiver;
use tokio::task::JoinHandle;
use tokio::time::Instant;

use super::adapter::{Adapter, Platform};
use super::intent::Request;
use super::permission::{self, Requirement};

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
/// the [`Adapter`] and ends when the download service has nothing to run.
pub struct Controller<P, D> {
    platform: Arc<P>,
    downloads: Arc<D>,
    runtime: Handle,
    origin: Instant,
    queue: Mutex<VecDeque<Command>>,
    run: Mutex<Option<Run<P>>>,
}

fn locked<T>(mutex: &Mutex<T>) -> MutexGuard<'_, T> {
    mutex.lock().unwrap_or_else(PoisonError::into_inner)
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
            queue: Mutex::new(VecDeque::new()),
            run: Mutex::new(None),
        })
    }

    /// Queues `command` and starts the service in the foreground; the
    /// service runs the queued commands in order.
    pub fn start(&self, command: Command) {
        locked(&self.queue).push_back(command);
        self.platform.start_service(Request::Queued);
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

    /// Stops the service.
    pub fn stop(&self) {
        self.platform.stop_service();
    }

    /// What the screen layer does about the notification permission.
    #[must_use]
    pub fn notification_permission(&self) -> Requirement {
        permission::requirement(
            self.platform.sdk_level(),
            self.platform.notifications_allowed(),
        )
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
        let previous = locked(&self.run).replace(Run { adapter, tasks });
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
            adapter.apply(&controller.downloads.on_event(&event), controller.now());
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
    /// `None` for a restart by the system or an unknown action. The commands
    /// run in the background; afterwards the service stops when the downloads
    /// are idle.
    pub fn on_command(self: &Arc<Self>, request: Option<Request>) {
        let Some(adapter) = locked(&self.run)
            .as_ref()
            .map(|run| Arc::clone(&run.adapter))
        else {
            return;
        };
        let commands = request.map_or_else(Vec::new, |request| {
            request.commands(&mut locked(&self.queue))
        });
        let controller = Arc::clone(self);
        self.runtime.spawn(async move {
            for command in commands {
                if let Err(error) = controller.downloads.handle(command).await {
                    log::error!("download command: {error}");
                }
            }
            adapter.apply_keep(controller.downloads.keep());
        });
    }

    /// The service was destroyed: stops following and posts what waits.
    pub fn on_destroy(&self) {
        let run = locked(&self.run).take();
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
