//! A loopback HTTP/1.1 server that records requests and replies as told.

use std::fmt::Write as _;
use std::net::SocketAddr;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::sync::Notify;
use tokio::task::JoinHandle;

/// One request as it arrived: names keep their case and order.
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

    /// The names of the headers among `wanted`, in arrival order.
    pub fn names_among(&self, wanted: &[&str]) -> Vec<String> {
        self.headers
            .iter()
            .filter(|(name, _)| wanted.iter().any(|want| want.eq_ignore_ascii_case(name)))
            .map(|(name, _)| name.clone())
            .collect()
    }
}

/// What the server sends back.
pub enum Reply {
    /// A complete response with a `Content-Length` body.
    Http {
        status: u16,
        headers: Vec<(String, String)>,
        body: Vec<u8>,
    },
    /// The inner reply after a pause.
    Delayed(Duration, Box<Reply>),
    /// The inner reply after a gate opens.
    Gated(Arc<Notify>, Box<Reply>),
    /// A chunked body, each chunk after its pause.
    Chunked {
        headers: Vec<(String, String)>,
        chunks: Vec<(Duration, Vec<u8>)>,
    },
    /// A chunked body whose second chunk waits for a gate.
    ChunkedGated {
        headers: Vec<(String, String)>,
        first: Vec<u8>,
        gate: Arc<Notify>,
        rest: Vec<u8>,
    },
    /// A head that announces `announced` body bytes, `sent` of them, and then
    /// the pause before the connection closes.
    Short {
        sent: Vec<u8>,
        announced: usize,
        pause: Duration,
    },
    /// These bytes and a close.
    Raw(Vec<u8>),
}

impl Reply {
    pub fn ok(body: &str) -> Self {
        Self::status(200, body)
    }

    pub fn status(status: u16, body: &str) -> Self {
        Self::Http {
            status,
            headers: Vec::new(),
            body: body.as_bytes().to_vec(),
        }
    }

    pub fn redirect(status: u16, location: &str) -> Self {
        Self::status(status, "").with("Location", location)
    }

    /// Adds a header to an `Http` reply.
    pub fn with(mut self, name: &str, value: &str) -> Self {
        if let Self::Http { headers, .. } = &mut self {
            headers.push((name.to_owned(), value.to_owned()));
        }
        self
    }

    pub fn after(self, pause: Duration) -> Self {
        Self::Delayed(pause, Box::new(self))
    }

    pub fn gated(self, gate: Arc<Notify>) -> Self {
        Self::Gated(gate, Box::new(self))
    }
}

pub struct Server {
    address: SocketAddr,
    log: Arc<Mutex<Vec<Recorded>>>,
    task: JoinHandle<()>,
}

impl Server {
    pub async fn start(handler: impl Fn(&Recorded) -> Reply + Send + Sync + 'static) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
        let address = listener.local_addr().expect("address");
        let log = Arc::new(Mutex::new(Vec::new()));
        let handler = Arc::new(handler);
        let recorded = Arc::clone(&log);
        let task = tokio::spawn(async move {
            while let Ok((stream, _)) = listener.accept().await {
                let handler = Arc::clone(&handler);
                let recorded = Arc::clone(&recorded);
                tokio::spawn(async move {
                    let _ = serve(stream, &*handler, &recorded).await;
                });
            }
        });
        Self { address, log, task }
    }

    pub fn url(&self, path: &str) -> String {
        format!("http://{}{path}", self.address)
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
}

impl Drop for Server {
    fn drop(&mut self) {
        self.task.abort();
    }
}

/// A local address nothing listens on.
pub async fn closed_url() -> String {
    let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
    let address = listener.local_addr().expect("address");
    drop(listener);
    format!("http://{address}/")
}

async fn serve(
    mut stream: TcpStream,
    handler: &(dyn Fn(&Recorded) -> Reply + Send + Sync),
    log: &Mutex<Vec<Recorded>>,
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
    write_reply(&mut stream, reply).await?;
    stream.shutdown().await
}

fn head(status: u16, headers: &[(String, String)], framing: &str) -> Vec<u8> {
    let mut text = format!("HTTP/1.1 {status} Reply\r\n{framing}Connection: close\r\n");
    for (name, value) in headers {
        let _ = write!(text, "{name}: {value}\r\n");
    }
    text.push_str("\r\n");
    text.into_bytes()
}

async fn write_reply(stream: &mut TcpStream, reply: Reply) -> std::io::Result<()> {
    let mut pending = vec![reply];
    while let Some(reply) = pending.pop() {
        match reply {
            Reply::Http {
                status,
                headers,
                body,
            } => {
                let framing = format!("Content-Length: {}\r\n", body.len());
                stream.write_all(&head(status, &headers, &framing)).await?;
                stream.write_all(&body).await?;
            }
            Reply::Delayed(pause, inner) => {
                tokio::time::sleep(pause).await;
                pending.push(*inner);
            }
            Reply::Gated(gate, inner) => {
                gate.notified().await;
                pending.push(*inner);
            }
            Reply::Chunked { headers, chunks } => {
                let framing = "Transfer-Encoding: chunked\r\n";
                stream.write_all(&head(200, &headers, framing)).await?;
                for (pause, chunk) in chunks {
                    tokio::time::sleep(pause).await;
                    stream
                        .write_all(format!("{:x}\r\n", chunk.len()).as_bytes())
                        .await?;
                    stream.write_all(&chunk).await?;
                    stream.write_all(b"\r\n").await?;
                    stream.flush().await?;
                }
                stream.write_all(b"0\r\n\r\n").await?;
            }
            Reply::ChunkedGated {
                headers,
                first,
                gate,
                rest,
            } => {
                let framing = "Transfer-Encoding: chunked\r\n";
                stream.write_all(&head(200, &headers, framing)).await?;
                stream
                    .write_all(format!("{:x}\r\n", first.len()).as_bytes())
                    .await?;
                stream.write_all(&first).await?;
                stream.write_all(b"\r\n").await?;
                stream.flush().await?;
                gate.notified().await;
                stream
                    .write_all(format!("{:x}\r\n", rest.len()).as_bytes())
                    .await?;
                stream.write_all(&rest).await?;
                stream.write_all(b"\r\n0\r\n\r\n").await?;
            }
            Reply::Short {
                sent,
                announced,
                pause,
            } => {
                let framing = format!("Content-Length: {announced}\r\n");
                stream.write_all(&head(200, &[], &framing)).await?;
                stream.write_all(&sent).await?;
                stream.flush().await?;
                tokio::time::sleep(pause).await;
            }
            Reply::Raw(bytes) => stream.write_all(&bytes).await?,
        }
    }
    Ok(())
}
