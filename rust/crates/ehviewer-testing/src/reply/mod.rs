//! What the server answers, and when.

use std::fmt::Write as _;
use std::io;
use std::sync::Arc;
use std::time::Duration;

use tokio::io::AsyncWriteExt;
use tokio::net::TcpStream;
use tokio::sync::{Barrier, Notify};
use tokio::time::sleep;

/// How long a stalled reply keeps its connection open: longer than any test.
const STALL: Duration = Duration::from_hours(1);

/// One chunk of a chunked body and what it waits for.
#[derive(Clone, Debug)]
pub struct Chunk {
    bytes: Vec<u8>,
    delay: Duration,
    gate: Option<Arc<Notify>>,
}

impl Chunk {
    /// A chunk that follows the previous one at once.
    #[must_use]
    pub fn new(bytes: impl AsRef<[u8]>) -> Self {
        Self {
            bytes: bytes.as_ref().to_vec(),
            delay: Duration::ZERO,
            gate: None,
        }
    }

    /// The chunk after `delay`.
    #[must_use]
    pub fn after(mut self, delay: Duration) -> Self {
        self.delay = delay;
        self
    }

    /// The chunk once `gate` is notified.
    #[must_use]
    pub fn gated(mut self, gate: Arc<Notify>) -> Self {
        self.gate = Some(gate);
        self
    }
}

/// How the bytes of a reply go out.
#[derive(Clone, Debug)]
enum Body {
    /// All of them, under their length.
    Whole(Vec<u8>),
    /// The first `sent` of them under the whole length, then nothing while
    /// the connection stays open.
    Stalled { bytes: Vec<u8>, sent: usize },
    /// These under the length `announced`, then a close after `pause`.
    Short {
        bytes: Vec<u8>,
        announced: usize,
        pause: Duration,
    },
    /// A chunked transfer.
    Chunked(Vec<Chunk>),
    /// These bytes in place of a response, head included.
    Raw(Vec<u8>),
}

/// What the server sends back.
#[derive(Clone, Debug)]
pub struct Reply {
    status: u16,
    headers: Vec<(String, String)>,
    body: Body,
    delay: Duration,
    gate: Option<Arc<Notify>>,
    barrier: Option<Arc<Barrier>>,
    counted: bool,
}

impl Reply {
    fn new(status: u16, body: Body) -> Self {
        Self {
            status,
            headers: Vec::new(),
            body,
            delay: Duration::ZERO,
            gate: None,
            barrier: None,
            counted: false,
        }
    }

    /// A complete response with `body`.
    #[must_use]
    pub fn ok(body: impl AsRef<[u8]>) -> Self {
        Self::status(200, body)
    }

    /// A complete response of the status `status` with `body`.
    #[must_use]
    pub fn status(status: u16, body: impl AsRef<[u8]>) -> Self {
        Self::new(status, Body::Whole(body.as_ref().to_vec()))
    }

    /// A 302 to `location`.
    #[must_use]
    pub fn redirect(location: &str) -> Self {
        Self::status(302, "").with("Location", location)
    }

    /// A chunked response.
    #[must_use]
    pub fn chunked(chunks: Vec<Chunk>) -> Self {
        Self::new(200, Body::Chunked(chunks))
    }

    /// A response that announces `announced` body bytes, sends `sent` and
    /// closes the connection after `pause`.
    #[must_use]
    pub fn short(sent: impl AsRef<[u8]>, announced: usize, pause: Duration) -> Self {
        Self::new(
            200,
            Body::Short {
                bytes: sent.as_ref().to_vec(),
                announced,
                pause,
            },
        )
    }

    /// `bytes` in place of a response, then a close.
    #[must_use]
    pub fn raw(bytes: impl AsRef<[u8]>) -> Self {
        Self::new(200, Body::Raw(bytes.as_ref().to_vec()))
    }

    /// The reply with one more header.
    #[must_use]
    pub fn with(mut self, name: &str, value: &str) -> Self {
        self.headers.push((name.to_owned(), value.to_owned()));
        self
    }

    /// The reply after `delay`.
    #[must_use]
    pub fn after(mut self, delay: Duration) -> Self {
        self.delay = delay;
        self
    }

    /// The reply once `gate` is notified.
    #[must_use]
    pub fn gated(mut self, gate: Arc<Notify>) -> Self {
        self.gate = Some(gate);
        self
    }

    /// The reply once every party of `barrier` arrived.
    #[must_use]
    pub fn with_barrier(mut self, barrier: Arc<Barrier>) -> Self {
        self.barrier = Some(barrier);
        self
    }

    /// The first `sent` body bytes of a complete response; the connection then
    /// stays open without the others.
    #[must_use]
    pub fn stalling_after(mut self, sent: usize) -> Self {
        if let Body::Whole(bytes) = self.body {
            self.body = Body::Stalled { bytes, sent };
        }
        self
    }

    /// The reply, whose request counts toward [`Server::peak`](crate::Server::peak).
    #[must_use]
    pub fn counted(mut self) -> Self {
        self.counted = true;
        self
    }

    pub(crate) fn is_counted(&self) -> bool {
        self.counted
    }

    /// Waits for what the reply waits for, then writes it to `stream`.
    pub(crate) async fn send(&self, stream: &mut TcpStream) -> io::Result<()> {
        if let Some(gate) = &self.gate {
            gate.notified().await;
        }
        if let Some(barrier) = &self.barrier {
            barrier.wait().await;
        }
        pause(self.delay).await;
        match &self.body {
            Body::Whole(bytes) => {
                stream.write_all(&self.sized(bytes.len())).await?;
                stream.write_all(bytes).await?;
            }
            Body::Stalled { bytes, sent } => {
                stream.write_all(&self.sized(bytes.len())).await?;
                stream.write_all(&bytes[..bytes.len().min(*sent)]).await?;
                stream.flush().await?;
                sleep(STALL).await;
            }
            Body::Short {
                bytes,
                announced,
                pause: open,
            } => {
                stream.write_all(&self.sized(*announced)).await?;
                stream.write_all(bytes).await?;
                stream.flush().await?;
                pause(*open).await;
            }
            Body::Chunked(chunks) => {
                stream
                    .write_all(&self.head("Transfer-Encoding: chunked"))
                    .await?;
                for chunk in chunks {
                    if let Some(gate) = &chunk.gate {
                        gate.notified().await;
                    }
                    pause(chunk.delay).await;
                    let size = format!("{:x}\r\n", chunk.bytes.len());
                    stream.write_all(size.as_bytes()).await?;
                    stream.write_all(&chunk.bytes).await?;
                    stream.write_all(b"\r\n").await?;
                    stream.flush().await?;
                }
                stream.write_all(b"0\r\n\r\n").await?;
            }
            Body::Raw(bytes) => stream.write_all(bytes).await?,
        }
        stream.shutdown().await
    }

    /// The response head of a body of `length` bytes.
    fn sized(&self, length: usize) -> Vec<u8> {
        self.head(&format!("Content-Length: {length}"))
    }

    /// The response head, with the header `framing` that says how long the body is.
    fn head(&self, framing: &str) -> Vec<u8> {
        let mut head = format!(
            "HTTP/1.1 {} Reply\r\n{framing}\r\nConnection: close\r\n",
            self.status
        );
        for (name, value) in &self.headers {
            let _ = write!(head, "{name}: {value}\r\n");
        }
        head.push_str("\r\n");
        head.into_bytes()
    }
}

/// Waits for `delay`; no delay does not touch the timer.
async fn pause(delay: Duration) {
    if !delay.is_zero() {
        sleep(delay).await;
    }
}
