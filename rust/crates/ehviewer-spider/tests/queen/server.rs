//! A loopback HTTP/1.1 server that records requests and replies as told.

use std::fmt::Write as _;
use std::net::SocketAddr;
use std::sync::atomic::{AtomicUsize, Ordering};
use std::sync::{Arc, Mutex};
use std::time::Duration;

use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::Notify;
use tokio::task::JoinHandle;

/// One request as it arrived.
#[derive(Clone, Debug)]
pub struct Recorded {
    pub method: String,
    pub target: String,
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
}

impl Recorded {
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(known, _)| known.eq_ignore_ascii_case(name))
            .map(|(_, value)| value.as_str())
    }

    /// The request target without its query.
    pub fn path(&self) -> &str {
        self.target.split('?').next().unwrap_or_default()
    }

    pub fn body_text(&self) -> String {
        String::from_utf8_lossy(&self.body).into_owned()
    }
}

/// What the server sends back.
#[derive(Clone, Debug)]
pub struct Reply {
    pub status: u16,
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
    /// How long the server waits before it answers.
    pub delay: Duration,
    /// Optional gate to wait on before answering.
    pub gate: Option<Arc<Notify>>,
    /// Sends only this many body bytes, then stalls with the connection open.
    pub stall_after: Option<usize>,
    /// Whether the request counts toward [`Server::peak`].
    pub counted: bool,
}

impl Reply {
    pub fn ok(body: impl AsRef<[u8]>) -> Self {
        Self::status(200, body)
    }

    pub fn status(status: u16, body: impl AsRef<[u8]>) -> Self {
        Self {
            status,
            headers: Vec::new(),
            body: body.as_ref().to_vec(),
            delay: Duration::ZERO,
            gate: None,
            stall_after: None,
            counted: false,
        }
    }

    pub fn redirect(location: &str) -> Self {
        Self::status(302, "").with("Location", location)
    }

    pub fn with(mut self, name: &str, value: &str) -> Self {
        self.headers.push((name.to_owned(), value.to_owned()));
        self
    }

    pub fn after(mut self, delay: Duration) -> Self {
        self.delay = delay;
        self
    }

    pub fn gated(mut self, gate: Arc<Notify>) -> Self {
        self.gate = Some(gate);
        self
    }

    pub fn stalling_after(mut self, bytes: usize) -> Self {
        self.stall_after = Some(bytes);
        self
    }

    pub fn counted(mut self) -> Self {
        self.counted = true;
        self
    }
}

pub struct Server {
    address: SocketAddr,
    log: Arc<Mutex<Vec<Recorded>>>,
    hit_notify: Arc<Notify>,
    peak: Arc<AtomicUsize>,
    task: JoinHandle<()>,
}

impl Server {
    pub async fn start(handler: impl Fn(&Recorded) -> Reply + Send + Sync + 'static) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
        let address = listener.local_addr().expect("address");
        let log = Arc::new(Mutex::new(Vec::new()));
        let hit_notify = Arc::new(Notify::new());
        let peak = Arc::new(AtomicUsize::new(0));
        let active = Arc::new(AtomicUsize::new(0));
        let handler = Arc::new(handler);
        let (recorded, peaked) = (Arc::clone(&log), Arc::clone(&peak));
        let notified = Arc::clone(&hit_notify);
        let task = tokio::spawn(async move {
            while let Ok((stream, _)) = listener.accept().await {
                let handler = Arc::clone(&handler);
                let recorded = Arc::clone(&recorded);
                let notified = Arc::clone(&notified);
                let peak = Arc::clone(&peaked);
                let active = Arc::clone(&active);
                tokio::spawn(async move {
                    let _ = serve(stream, &*handler, &recorded, &notified, &peak, &active).await;
                });
            }
        });
        Self {
            address,
            log,
            hit_notify,
            peak,
            task,
        }
    }

    /// The `http` origin of the server.
    pub fn origin(&self) -> String {
        format!("http://{}", self.address)
    }

    pub fn requests(&self) -> Vec<Recorded> {
        self.log.lock().expect("log").clone()
    }

    pub fn paths(&self) -> Vec<String> {
        self.requests()
            .iter()
            .map(|request| request.path().to_owned())
            .collect()
    }

    /// The requests whose path starts with `prefix`.
    pub fn under(&self, prefix: &str) -> Vec<Recorded> {
        self.requests()
            .into_iter()
            .filter(|request| request.path().starts_with(prefix))
            .collect()
    }

    /// Waits until at least `count` requests under `prefix` arrive.
    pub async fn wait_under(&self, prefix: &str, count: usize) {
        loop {
            let notified = self.hit_notify.notified();
            if self.under(prefix).len() >= count {
                return;
            }
            notified.await;
        }
    }

    /// The most counted requests that were in flight at once.
    pub fn peak(&self) -> usize {
        self.peak.load(Ordering::SeqCst)
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        self.task.abort();
    }
}

async fn serve(
    mut stream: TcpStream,
    handler: &(dyn Fn(&Recorded) -> Reply + Send + Sync),
    log: &Mutex<Vec<Recorded>>,
    hit_notify: &Notify,
    peak: &AtomicUsize,
    active: &AtomicUsize,
) -> std::io::Result<()> {
    let mut buffer = Vec::new();
    let head_end = loop {
        if let Some(position) = buffer.windows(4).position(|window| window == b"\r\n\r\n") {
            break position + 4;
        }
        let mut chunk = [0_u8; 4096];
        let read = stream.read(&mut chunk).await?;
        if read == 0 {
            return Ok(());
        }
        buffer.extend_from_slice(&chunk[..read]);
    };
    let head = String::from_utf8_lossy(&buffer[..head_end]).into_owned();
    let mut lines = head.split("\r\n");
    let mut request_line = lines.next().unwrap_or_default().split(' ');
    let method = request_line.next().unwrap_or_default().to_owned();
    let target = request_line.next().unwrap_or_default().to_owned();
    let headers: Vec<(String, String)> = lines
        .filter(|line| !line.is_empty())
        .filter_map(|line| line.split_once(": "))
        .map(|(name, value)| (name.to_owned(), value.to_owned()))
        .collect();
    let length = headers
        .iter()
        .find(|(name, _)| name.eq_ignore_ascii_case("content-length"))
        .and_then(|(_, value)| value.parse::<usize>().ok())
        .unwrap_or(0);
    while buffer.len() < head_end + length {
        let mut chunk = [0_u8; 4096];
        let read = stream.read(&mut chunk).await?;
        if read == 0 {
            break;
        }
        buffer.extend_from_slice(&chunk[..read]);
    }
    let recorded = Recorded {
        method,
        target,
        headers,
        body: buffer[head_end..].to_vec(),
    };
    let reply = handler(&recorded);
    log.lock().expect("log").push(recorded);
    hit_notify.notify_waiters();
    if reply.counted {
        let now = active.fetch_add(1, Ordering::SeqCst) + 1;
        peak.fetch_max(now, Ordering::SeqCst);
    }
    if let Some(gate) = &reply.gate {
        gate.notified().await;
    }
    if !reply.delay.is_zero() {
        tokio::time::sleep(reply.delay).await;
    }
    let result = respond(&mut stream, &reply).await;
    if reply.counted {
        active.fetch_sub(1, Ordering::SeqCst);
    }
    result
}

async fn respond(stream: &mut TcpStream, reply: &Reply) -> std::io::Result<()> {
    let mut head = format!(
        "HTTP/1.1 {} Reply\r\nContent-Length: {}\r\nConnection: close\r\n",
        reply.status,
        reply.body.len()
    );
    for (name, value) in &reply.headers {
        let _ = write!(head, "{name}: {value}\r\n");
    }
    head.push_str("\r\n");
    stream.write_all(head.as_bytes()).await?;
    if let Some(sent) = reply.stall_after {
        stream
            .write_all(&reply.body[..sent.min(reply.body.len())])
            .await?;
        stream.flush().await?;
        tokio::time::sleep(Duration::from_hours(1)).await;
        return Ok(());
    }
    stream.write_all(&reply.body).await?;
    stream.shutdown().await
}
