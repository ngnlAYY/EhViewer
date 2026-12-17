//! A loopback HTTP/1.1 server that plays the gallery site and the image hosts.

use std::net::SocketAddr;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::Notify;
use tokio::task::JoinHandle;

/// One request as it arrived.
#[derive(Clone, Debug)]
pub struct Recorded {
    pub target: String,
    pub body: String,
}

impl Recorded {
    /// The request target without its query.
    pub fn path(&self) -> &str {
        self.target.split('?').next().unwrap_or_default()
    }

    /// The integer value of a query parameter, zero when absent.
    pub fn query(&self, name: &str) -> usize {
        self.target
            .split_once('?')
            .map(|(_, query)| query)
            .unwrap_or_default()
            .split('&')
            .filter_map(|pair| pair.split_once('='))
            .find(|(key, _)| *key == name)
            .and_then(|(_, value)| value.parse().ok())
            .unwrap_or(0)
    }
}

/// What the server sends back.
#[derive(Clone, Debug)]
pub struct Reply {
    pub status: u16,
    pub body: Vec<u8>,
    /// Optional gate to wait on before answering.
    pub gate: Option<Arc<Notify>>,
    /// Sends only this many body bytes, then stalls with the connection open.
    pub stall_after: Option<usize>,
}

impl Reply {
    pub fn ok(body: impl AsRef<[u8]>) -> Self {
        Self::status(200, body)
    }

    pub fn status(status: u16, body: impl AsRef<[u8]>) -> Self {
        Self {
            status,
            body: body.as_ref().to_vec(),
            gate: None,
            stall_after: None,
        }
    }

    pub fn gated(mut self, gate: Arc<Notify>) -> Self {
        self.gate = Some(gate);
        self
    }

    pub fn stalling_after(mut self, bytes: usize) -> Self {
        self.stall_after = Some(bytes);
        self
    }
}

pub struct Server {
    address: SocketAddr,
    log: Arc<Mutex<Vec<Recorded>>>,
    hit_notify: Arc<Notify>,
    task: JoinHandle<()>,
}

impl Server {
    pub async fn start(handler: impl Fn(&Recorded) -> Reply + Send + Sync + 'static) -> Self {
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

    /// Waits until at least `count` requests whose path starts with `prefix` arrive.
    pub async fn wait_prefix(&self, prefix: &str, count: usize) {
        loop {
            let notified = self.hit_notify.notified();
            let hits = self
                .log
                .lock()
                .expect("log")
                .iter()
                .filter(|request| request.path().starts_with(prefix))
                .count();
            if hits >= count {
                return;
            }
            notified.await;
        }
    }

    /// A function that reports the paths requested so far, in order.
    pub fn paths_handle(&self) -> impl Fn() -> Vec<String> + use<> {
        let log = Arc::clone(&self.log);
        move || {
            log.lock()
                .expect("log")
                .iter()
                .map(|request| request.path().to_owned())
                .collect()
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
    handler: &(dyn Fn(&Recorded) -> Reply + Send + Sync),
    log: &Mutex<Vec<Recorded>>,
    hit_notify: &Notify,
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
    let target = head
        .lines()
        .next()
        .and_then(|line| line.split(' ').nth(1))
        .unwrap_or_default()
        .to_owned();
    let length = head
        .lines()
        .filter_map(|line| line.split_once(": "))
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
        target,
        body: String::from_utf8_lossy(&buffer[head_end..]).into_owned(),
    };
    let reply = handler(&recorded);
    log.lock().expect("log").push(recorded);
    hit_notify.notify_waiters();
    if let Some(gate) = reply.gate {
        gate.notified().await;
    }
    let head = format!(
        "HTTP/1.1 {} Reply\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        reply.status,
        reply.body.len()
    );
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
