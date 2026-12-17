//! A loopback HTTP/1.1 server that plays the image hosts.

use std::net::SocketAddr;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::{Barrier, Notify};
use tokio::task::JoinHandle;

/// What the server sends back.
#[derive(Clone, Debug)]
pub struct Reply {
    pub status: u16,
    pub body: Vec<u8>,
    /// How long the server waits before it answers.
    pub delay: Duration,
    /// Optional gate to wait on before answering.
    pub gate: Option<Arc<Notify>>,
    /// Optional barrier to wait on before answering.
    pub barrier: Option<Arc<Barrier>>,
}

impl Reply {
    pub fn ok(body: impl AsRef<[u8]>) -> Self {
        Self::status(200, body)
    }

    pub fn status(status: u16, body: impl AsRef<[u8]>) -> Self {
        Self {
            status,
            body: body.as_ref().to_vec(),
            delay: Duration::ZERO,
            gate: None,
            barrier: None,
        }
    }

    pub fn after(mut self, delay: Duration) -> Self {
        self.delay = delay;
        self
    }

    pub fn gated(mut self, gate: Arc<Notify>) -> Self {
        self.gate = Some(gate);
        self
    }

    pub fn with_barrier(mut self, barrier: Arc<Barrier>) -> Self {
        self.barrier = Some(barrier);
        self
    }
}

pub struct Server {
    address: SocketAddr,
    log: Arc<Mutex<Vec<String>>>,
    hit_notify: Arc<Notify>,
    task: JoinHandle<()>,
}

impl Server {
    pub async fn start(handler: impl Fn(&str) -> Reply + Send + Sync + 'static) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
        let address = listener.local_addr().expect("address");
        let log = Arc::new(Mutex::new(Vec::new()));
        let hit_notify = Arc::new(Notify::new());
        let handler = Arc::new(handler);
        let recorded = Arc::clone(&log);
        let notified = Arc::clone(&hit_notify);
        let task = tokio::spawn(async move {
            while let Ok((stream, _)) = listener.accept().await {
                let handler = Arc::clone(&handler);
                let recorded = Arc::clone(&recorded);
                let notified = Arc::clone(&notified);
                tokio::spawn(async move {
                    let _ = serve(stream, &*handler, &recorded, &notified).await;
                });
            }
        });
        Self {
            address,
            log,
            hit_notify,
            task,
        }
    }

    /// The `http` origin of the server.
    pub fn origin(&self) -> String {
        format!("http://{}", self.address)
    }

    /// How many requests for `path` arrived.
    pub fn hits(&self, path: &str) -> usize {
        self.log
            .lock()
            .expect("log")
            .iter()
            .filter(|requested| *requested == path)
            .count()
    }

    /// Waits until at least `count` requests for `path` have arrived.
    pub async fn wait_hits(&self, path: &str, count: usize) {
        loop {
            let notified = self.hit_notify.notified();
            if self.hits(path) >= count {
                return;
            }
            notified.await;
        }
    }
}

impl Drop for Server {
    fn drop(&mut self) {
        self.task.abort();
    }
}

async fn serve(
    mut stream: TcpStream,
    handler: &(dyn Fn(&str) -> Reply + Send + Sync),
    log: &Mutex<Vec<String>>,
    hit_notify: &Notify,
) -> std::io::Result<()> {
    let mut buffer = Vec::new();
    loop {
        if buffer.windows(4).any(|window| window == b"\r\n\r\n") {
            break;
        }
        let mut chunk = [0_u8; 4096];
        let read = stream.read(&mut chunk).await?;
        if read == 0 {
            return Ok(());
        }
        buffer.extend_from_slice(&chunk[..read]);
    }
    let head = String::from_utf8_lossy(&buffer).into_owned();
    let target = head
        .lines()
        .next()
        .and_then(|line| line.split(' ').nth(1))
        .unwrap_or_default();
    let path = target.split('?').next().unwrap_or_default().to_owned();
    let reply = handler(&path);
    log.lock().expect("log").push(path);
    hit_notify.notify_waiters();
    if let Some(gate) = reply.gate {
        gate.notified().await;
    }
    if let Some(barrier) = reply.barrier {
        barrier.wait().await;
    }
    if !reply.delay.is_zero() {
        tokio::time::sleep(reply.delay).await;
    }
    let head = format!(
        "HTTP/1.1 {} Reply\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        reply.status,
        reply.body.len()
    );
    stream.write_all(head.as_bytes()).await?;
    stream.write_all(&reply.body).await?;
    stream.shutdown().await
}
