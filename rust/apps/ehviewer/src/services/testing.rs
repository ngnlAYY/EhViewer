//! Loopback servers and engines for the tests of the startup steps.

use std::fmt::Write as _;
use std::net::SocketAddr;
use std::sync::{Arc, Condvar, Mutex, OnceLock};

use ehviewer_engine::Engine;
use ehviewer_http::{Config, MemoryJar, Route};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener as AsyncListener, TcpSocket, TcpStream};
use tokio::task::JoinHandle;

/// The hosts the application talks to.
pub const HOSTS: [&str; 6] = [
    "e-hentai.org",
    "exhentai.org",
    "api.e-hentai.org",
    "s.exhentai.org",
    "forums.e-hentai.org",
    "raw.githubusercontent.com",
];

/// What a loopback server answers.
pub struct Reply {
    pub status: u16,
    pub headers: Vec<(String, String)>,
    pub body: Vec<u8>,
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
        }
    }

    /// The reply with one more header.
    pub fn with(mut self, name: &str, value: &str) -> Self {
        self.headers.push((name.to_owned(), value.to_owned()));
        self
    }
}

/// A loopback HTTP/1.1 server that records the targets it is asked for.
pub struct Server {
    address: SocketAddr,
    targets: Arc<(Mutex<Vec<String>>, Condvar)>,
    task: JoinHandle<()>,
}

impl Server {
    /// Serves `handler`'s reply to each request target.
    pub async fn start(handler: impl Fn(&str) -> Reply + Send + Sync + 'static) -> Self {
        let listener = AsyncListener::bind("127.0.0.1:0").await.expect("bind");
        let address = listener.local_addr().expect("address");
        let targets = Arc::new((Mutex::new(Vec::new()), Condvar::new()));
        let handler = Arc::new(handler);
        let log = Arc::clone(&targets);
        let task = tokio::spawn(async move {
            while let Ok((stream, _)) = listener.accept().await {
                let handler = Arc::clone(&handler);
                let log = Arc::clone(&log);
                tokio::spawn(async move {
                    let _ = serve(stream, &*handler, &log).await;
                });
            }
        });
        Self {
            address,
            targets,
            task,
        }
    }

    /// The `http` origin of the server.
    pub fn origin(&self) -> String {
        format!("http://{}", self.address)
    }

    /// The request targets so far, in order.
    pub fn targets(&self) -> Vec<String> {
        self.targets.0.lock().expect("log").clone()
    }

    /// Blocks until `target` appears in the recorded request targets.
    pub fn wait_target(&self, target: &str) {
        let (lock, condvar) = &*self.targets;
        let mut guard = lock.lock().expect("log");
        while !guard.iter().any(|recorded| recorded == target) {
            guard = condvar.wait(guard).expect("log");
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
    log: &(Mutex<Vec<String>>, Condvar),
) -> std::io::Result<()> {
    let mut buffer = Vec::new();
    while !buffer.windows(4).any(|window| window == b"\r\n\r\n") {
        let mut chunk = [0_u8; 4096];
        let read = stream.read(&mut chunk).await?;
        if read == 0 {
            return Ok(());
        }
        buffer.extend_from_slice(&chunk[..read]);
    }
    let head = String::from_utf8_lossy(&buffer).into_owned();
    let target = head.split(' ').nth(1).unwrap_or_default().to_owned();
    let reply = handler(&target);
    log.0.lock().expect("log").push(target);
    log.1.notify_all();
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
    stream.write_all(&reply.body).await?;
    stream.shutdown().await
}

/// The origin of a loopback port nobody listens on. The port stays bound,
/// without listening, for the whole run, so no server of another test takes it.
pub fn closed_origin() -> String {
    static CLOSED: OnceLock<(TcpSocket, String)> = OnceLock::new();
    let (_, origin) = CLOSED.get_or_init(|| {
        let socket = TcpSocket::new_v4().expect("socket");
        socket
            .bind(SocketAddr::from(([127, 0, 0, 1], 0)))
            .expect("bind");
        let origin = format!("http://{}", socket.local_addr().expect("address"));
        (socket, origin)
    });
    origin.clone()
}

/// Routes of every host to `origin`.
pub fn routes(origin: &str) -> Vec<Route> {
    HOSTS
        .iter()
        .map(|host| Route {
            host: (*host).to_owned(),
            origin: origin.to_owned(),
        })
        .collect()
}

/// An engine whose hosts are served by `origin`.
pub fn engine(origin: &str) -> Engine {
    let mut config = Config::new("140.0.0.0");
    config.routes = routes(origin);
    Engine::new(config, Arc::new(MemoryJar::new())).expect("engine")
}
