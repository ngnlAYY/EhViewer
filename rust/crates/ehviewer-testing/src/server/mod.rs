//! The server and what it recorded.

use std::io;
use std::net::SocketAddr;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Condvar, Mutex, MutexGuard, OnceLock};

use tokio::io::AsyncReadExt;
use tokio::net::{TcpListener, TcpSocket, TcpStream};
use tokio::sync::Notify;
use tokio::task::JoinHandle;

use crate::reply::Reply;
use crate::request::Recorded;

type Handler = dyn Fn(&Recorded) -> Reply + Send + Sync;

/// What the connections tell the test.
#[derive(Default)]
struct Log {
    requests: Mutex<Vec<Recorded>>,
    /// Wakes the tasks that wait for a request.
    arrived: Notify,
    /// Wakes the threads that wait for a request.
    blocked: Condvar,
    active: AtomicUsize,
    peak: AtomicUsize,
}

impl Log {
    fn requests(&self) -> MutexGuard<'_, Vec<Recorded>> {
        self.requests
            .lock()
            .expect("no handler panics with the log")
    }

    fn record(&self, request: Recorded) {
        self.requests().push(request);
        self.arrived.notify_waiters();
        self.blocked.notify_all();
    }

    fn count(&self, wanted: impl Fn(&Recorded) -> bool) -> usize {
        self.requests()
            .iter()
            .filter(|request| wanted(request))
            .count()
    }
}

/// A loopback HTTP/1.1 server that records its requests and answers each on a
/// connection of its own.
pub struct Server {
    address: SocketAddr,
    log: Arc<Log>,
    task: JoinHandle<()>,
}

impl Server {
    /// A server on a free port that answers with what `handler` gives.
    ///
    /// # Panics
    ///
    /// Panics when no loopback port can be bound.
    pub async fn start(handler: impl Fn(&Recorded) -> Reply + Send + Sync + 'static) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").await.expect("a free port");
        let address = listener.local_addr().expect("a bound address");
        let log = Arc::new(Log::default());
        let handler: Arc<Handler> = Arc::new(handler);
        let recorded = Arc::clone(&log);
        let task = tokio::spawn(async move {
            while let Ok((stream, _)) = listener.accept().await {
                let handler = Arc::clone(&handler);
                let log = Arc::clone(&recorded);
                tokio::spawn(async move {
                    // A client that goes away ends its connection only.
                    let _ = serve(stream, &*handler, &log).await;
                });
            }
        });
        Self { address, log, task }
    }

    /// The `http` origin of the server.
    #[must_use]
    pub fn origin(&self) -> String {
        format!("http://{}", self.address)
    }

    /// The URL of `path` on the server.
    #[must_use]
    pub fn url(&self, path: &str) -> String {
        format!("http://{}{path}", self.address)
    }

    /// The requests so far, in order.
    #[must_use]
    pub fn requests(&self) -> Vec<Recorded> {
        self.log.requests().clone()
    }

    /// The request targets so far, in order.
    #[must_use]
    pub fn targets(&self) -> Vec<String> {
        self.collect(|request| request.target.clone())
    }

    /// The paths requested so far, in order.
    #[must_use]
    pub fn paths(&self) -> Vec<String> {
        self.collect(|request| request.path().to_owned())
    }

    /// A function that gives [`paths`](Self::paths) and outlives the server.
    pub fn paths_handle(&self) -> impl Fn() -> Vec<String> + use<> {
        let log = Arc::clone(&self.log);
        move || {
            log.requests()
                .iter()
                .map(|request| request.path().to_owned())
                .collect()
        }
    }

    fn collect(&self, read: impl Fn(&Recorded) -> String) -> Vec<String> {
        self.log.requests().iter().map(read).collect()
    }

    /// The requests whose path starts with `prefix`.
    #[must_use]
    pub fn under(&self, prefix: &str) -> Vec<Recorded> {
        let mut requests = self.requests();
        requests.retain(|request| request.path().starts_with(prefix));
        requests
    }

    /// How many requests for `path` arrived.
    #[must_use]
    pub fn hits(&self, path: &str) -> usize {
        self.log.count(|request| request.path() == path)
    }

    /// Waits until at least `count` requests for `path` arrived.
    pub async fn wait_hits(&self, path: &str, count: usize) {
        self.wait(count, |request| request.path() == path).await;
    }

    /// Waits until at least `count` requests whose path starts with `prefix`
    /// arrived.
    pub async fn wait_under(&self, prefix: &str, count: usize) {
        self.wait(count, |request| request.path().starts_with(prefix))
            .await;
    }

    async fn wait(&self, count: usize, wanted: impl Fn(&Recorded) -> bool) {
        loop {
            // Listening starts before the count, so no request falls between.
            let arrived = self.log.arrived.notified();
            if self.log.count(&wanted) >= count {
                return;
            }
            arrived.await;
        }
    }

    /// Blocks the thread until `target` was requested.
    ///
    /// # Panics
    ///
    /// Panics when a connection panicked.
    pub fn wait_target(&self, target: &str) {
        drop(
            self.log
                .blocked
                .wait_while(self.log.requests(), |requests| {
                    !requests.iter().any(|request| request.target == target)
                })
                .expect("no handler panics with the log"),
        );
    }

    /// The most [counted](Reply::counted) requests that were in flight at once.
    #[must_use]
    pub fn peak(&self) -> usize {
        self.log.peak.load(Ordering::SeqCst)
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        self.task.abort();
    }
}

/// The origin of a loopback port nobody listens on. The port stays bound,
/// without listening, for the whole run, so no server of another test takes it.
///
/// # Panics
///
/// Panics when no loopback port can be bound.
#[must_use]
pub fn closed_origin() -> String {
    static CLOSED: OnceLock<(TcpSocket, String)> = OnceLock::new();
    let (_, origin) = CLOSED.get_or_init(|| {
        let socket = TcpSocket::new_v4().expect("a socket");
        socket
            .bind(SocketAddr::from(([127, 0, 0, 1], 0)))
            .expect("a free port");
        let address = socket.local_addr().expect("a bound address");
        (socket, format!("http://{address}"))
    });
    origin.clone()
}

/// Reads one request of `stream`, records it and answers it.
async fn serve(mut stream: TcpStream, handler: &Handler, log: &Log) -> io::Result<()> {
    let Some(request) = read(&mut stream).await? else {
        return Ok(());
    };
    let reply = handler(&request);
    log.record(request);
    if !reply.is_counted() {
        return reply.send(&mut stream).await;
    }
    let active = log.active.fetch_add(1, Ordering::SeqCst) + 1;
    log.peak.fetch_max(active, Ordering::SeqCst);
    let sent = reply.send(&mut stream).await;
    log.active.fetch_sub(1, Ordering::SeqCst);
    sent
}

/// The request `stream` brings; `None` when it closes before the head ends.
async fn read(stream: &mut TcpStream) -> io::Result<Option<Recorded>> {
    const END: &[u8] = b"\r\n\r\n";
    let mut buffer = Vec::with_capacity(4096);
    let head = loop {
        if let Some(position) = buffer.windows(END.len()).position(|window| window == END) {
            break position + END.len();
        }
        if stream.read_buf(&mut buffer).await? == 0 {
            return Ok(None);
        }
    };
    let mut request = Recorded::of(&String::from_utf8_lossy(&buffer[..head]));
    let length = request
        .header("content-length")
        .and_then(|value| value.parse().ok())
        .unwrap_or(0);
    request.body = buffer.split_off(head);
    while request.body.len() < length {
        if stream.read_buf(&mut request.body).await? == 0 {
            break;
        }
    }
    Ok(Some(request))
}
