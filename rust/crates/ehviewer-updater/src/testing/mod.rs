//! Loopback servers and package fixtures for the tests.

use std::io::{Cursor, Write};
use std::net::SocketAddr;
use std::sync::{Arc, Mutex};
use std::time::Duration;

use ehviewer_engine::Engine;
use ehviewer_http::{Config, MemoryJar};
use tokio::io::{AsyncReadExt, AsyncWriteExt};
use tokio::net::{TcpListener, TcpStream};
use tokio::task::JoinHandle;
use zip::{CompressionMethod, ZipWriter, write::SimpleFileOptions};

/// One request as it arrived.
#[derive(Clone, Debug)]
pub struct Recorded {
    pub path: String,
    pub headers: Vec<(String, String)>,
}

impl Recorded {
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(known, _)| known.eq_ignore_ascii_case(name))
            .map(|(_, value)| value.as_str())
    }
}

/// What the server answers.
pub enum Reply {
    /// A complete response.
    Body(u16, Vec<u8>),
    /// A chunked response, each chunk after its pause.
    Chunks(Vec<(Duration, Vec<u8>)>),
    /// The response head after a pause, then the body.
    After(Duration, Vec<u8>),
}

impl Reply {
    pub fn ok(body: impl AsRef<[u8]>) -> Self {
        Self::Body(200, body.as_ref().to_vec())
    }
}

/// A loopback HTTP/1.1 server that records its requests.
pub struct Server {
    address: SocketAddr,
    requests: Arc<Mutex<Vec<Recorded>>>,
    task: JoinHandle<()>,
}

impl Server {
    pub async fn start(handler: impl Fn(&Recorded) -> Reply + Send + Sync + 'static) -> Self {
        let listener = TcpListener::bind("127.0.0.1:0").await.expect("bind");
        let address = listener.local_addr().expect("address");
        let requests = Arc::new(Mutex::new(Vec::new()));
        let handler = Arc::new(handler);
        let log = Arc::clone(&requests);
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
            requests,
            task,
        }
    }

    /// The URL of `path` on the server.
    pub fn url(&self, path: &str) -> String {
        format!("http://{}{path}", self.address)
    }

    pub fn requests(&self) -> Vec<Recorded> {
        self.requests.lock().expect("log").clone()
    }

    pub fn paths(&self) -> Vec<String> {
        self.requests()
            .into_iter()
            .map(|request| request.path)
            .collect()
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
) -> std::io::Result<()> {
    let mut head = Vec::new();
    let mut byte = [0_u8; 1];
    while !head.ends_with(b"\r\n\r\n") {
        if stream.read(&mut byte).await? == 0 {
            return Ok(());
        }
        head.push(byte[0]);
    }
    let text = String::from_utf8_lossy(&head).into_owned();
    let mut lines = text.lines();
    let path = lines
        .next()
        .and_then(|line| line.split(' ').nth(1))
        .unwrap_or_default()
        .to_owned();
    let headers = lines
        .filter_map(|line| line.split_once(": "))
        .map(|(name, value)| (name.to_owned(), value.to_owned()))
        .collect();
    let request = Recorded { path, headers };
    log.lock().expect("log").push(request.clone());
    match handler(&request) {
        Reply::Body(status, body) => respond(&mut stream, status, &body).await,
        Reply::After(pause, body) => {
            tokio::time::sleep(pause).await;
            respond(&mut stream, 200, &body).await
        }
        Reply::Chunks(chunks) => {
            stream
                .write_all(b"HTTP/1.1 200 OK\r\nTransfer-Encoding: chunked\r\n\r\n")
                .await?;
            for (pause, chunk) in chunks {
                tokio::time::sleep(pause).await;
                stream
                    .write_all(format!("{:x}\r\n", chunk.len()).as_bytes())
                    .await?;
                stream.write_all(&chunk).await?;
                stream.write_all(b"\r\n").await?;
                stream.flush().await?;
            }
            stream.write_all(b"0\r\n\r\n").await
        }
    }
}

async fn respond(stream: &mut TcpStream, status: u16, body: &[u8]) -> std::io::Result<()> {
    let head = format!(
        "HTTP/1.1 {status} X\r\nContent-Length: {}\r\nConnection: close\r\n\r\n",
        body.len()
    );
    stream.write_all(head.as_bytes()).await?;
    stream.write_all(body).await?;
    stream.shutdown().await
}

/// An engine with a transport that reaches loopback servers and no cookies.
pub fn engine() -> Engine {
    Engine::new(Config::new("141.0.7390.122"), Arc::new(MemoryJar::new())).expect("engine")
}

/// A binary manifest whose root element declares the package `package`.
pub fn manifest(package: &str) -> Vec<u8> {
    fn chunk(kind: u16, header: u16, body: &[u8]) -> Vec<u8> {
        let mut bytes = Vec::new();
        bytes.extend(kind.to_le_bytes());
        bytes.extend(header.to_le_bytes());
        bytes.extend((8 + u32::try_from(body.len()).unwrap()).to_le_bytes());
        bytes.extend_from_slice(body);
        bytes
    }
    let strings = ["package", "manifest", package];
    let mut offsets = Vec::new();
    let mut data = Vec::new();
    for text in strings {
        offsets.extend(u32::try_from(data.len()).unwrap().to_le_bytes());
        data.extend(u16::try_from(text.len()).unwrap().to_le_bytes());
        for unit in text.encode_utf16() {
            data.extend(unit.to_le_bytes());
        }
        data.extend([0, 0]);
    }
    let mut pool = Vec::new();
    pool.extend(3_u32.to_le_bytes());
    pool.extend(0_u32.to_le_bytes());
    pool.extend(0_u32.to_le_bytes());
    pool.extend(u32::try_from(28 + offsets.len()).unwrap().to_le_bytes());
    pool.extend(0_u32.to_le_bytes());
    pool.extend(offsets);
    pool.extend(data);
    let mut element = Vec::new();
    element.extend(0_u32.to_le_bytes());
    for value in [u32::MAX, u32::MAX, 1] {
        element.extend(value.to_le_bytes());
    }
    element.extend([20, 0, 20, 0, 1, 0, 0, 0, 0, 0, 0, 0]);
    element.extend(u32::MAX.to_le_bytes());
    element.extend(0_u32.to_le_bytes());
    element.extend(2_u32.to_le_bytes());
    element.extend([8, 0, 0, 3]);
    element.extend(2_u32.to_le_bytes());
    let mut file = chunk(1, 28, &pool);
    file.extend(chunk(0x0102, 16, &element));
    chunk(3, 8, &file)
}

/// A ZIP of the entries, stored.
pub fn zip(entries: &[(&str, &[u8])]) -> Vec<u8> {
    let mut writer = ZipWriter::new(Cursor::new(Vec::new()));
    for (name, bytes) in entries {
        writer
            .start_file(
                *name,
                SimpleFileOptions::default().compression_method(CompressionMethod::Deflated),
            )
            .expect("entry");
        writer.write_all(bytes).expect("bytes");
    }
    writer.finish().expect("zip").into_inner()
}

/// An APK of the application `package`.
pub fn apk(package: &str) -> Vec<u8> {
    zip(&[
        ("classes.dex", b"dex"),
        ("AndroidManifest.xml", &manifest(package)),
    ])
}
