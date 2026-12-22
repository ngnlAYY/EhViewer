//! The transport's results.

use bytes::Bytes;
use url::Url;

use crate::error::Error;
use crate::headers::Headers;

/// A response read to its end.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Response {
    /// The HTTP status code.
    pub status: u16,
    /// The URL of the last request: the final URL after the redirects followed.
    pub url: Url,
    /// The headers.
    pub headers: Headers,
    /// The body, decoded from any content encoding.
    pub body: Vec<u8>,
}

impl Response {
    /// A response of the given parts.
    #[must_use]
    pub fn new(status: u16, url: Url, headers: Headers, body: Vec<u8>) -> Self {
        Self {
            status,
            url,
            headers,
            body,
        }
    }

    /// Whether the status is 2xx.
    #[must_use]
    pub fn is_success(&self) -> bool {
        (200..300).contains(&self.status)
    }

    /// The body as UTF-8 text; malformed sequences become U+FFFD.
    #[must_use]
    pub fn text(&self) -> String {
        String::from_utf8_lossy(&self.body).into_owned()
    }
}

/// The head of a response whose body was not read.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Head {
    /// The HTTP status code.
    pub status: u16,
    /// The URL of the last request: the final URL after the redirects followed.
    pub url: Url,
    /// The headers.
    pub headers: Headers,
}

/// A response whose body the caller drains chunk by chunk.
#[derive(Debug)]
pub struct Download {
    /// The HTTP status code.
    pub status: u16,
    /// The URL of the last request.
    pub url: Url,
    /// The headers.
    pub headers: Headers,
    body: reqwest::Response,
}

impl Download {
    pub(crate) fn new(url: Url, mut response: reqwest::Response) -> Self {
        Self {
            status: response.status().as_u16(),
            url,
            headers: Headers::new(std::mem::take(response.headers_mut())),
            body: response,
        }
    }

    /// The body length announced by the server, when it is known.
    #[must_use]
    pub fn content_length(&self) -> Option<u64> {
        self.body.content_length()
    }

    /// The next chunk of the body, decoded from any content encoding, or
    /// `None` at the end.
    ///
    /// # Errors
    /// [`Error::Timeout`] or [`Error::Transfer`] when the body fails.
    pub async fn chunk(&mut self) -> Result<Option<Bytes>, Error> {
        self.body.chunk().await.map_err(Error::from_reqwest)
    }

    /// The rest of the body, of at most `limit` bytes. The buffer is reserved
    /// once from the announced length.
    ///
    /// # Errors
    /// [`Error::BodyTooLarge`] when the body passes `limit` or an announced
    /// length within it cannot be allocated, and the errors of
    /// [`Download::chunk`].
    pub async fn collect(&mut self, limit: usize) -> Result<Vec<u8>, Error> {
        let too_large = || Error::BodyTooLarge { limit };
        let announced = self.content_length().map_or(0, |length| {
            usize::try_from(length).map_or(limit, |length| length.min(limit))
        });
        let mut body = Vec::new();
        body.try_reserve_exact(announced).map_err(|_| too_large())?;
        while let Some(chunk) = self.chunk().await? {
            if chunk.len() > limit.saturating_sub(body.len()) {
                return Err(too_large());
            }
            body.extend_from_slice(&chunk);
        }
        Ok(body)
    }
}

#[cfg(test)]
mod tests;
