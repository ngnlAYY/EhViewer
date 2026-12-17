//! JSON API requests and the key that signs them.

use std::fmt;

use ehviewer_net::exchange::{Method, Plan};
use serde_json::Value;

use crate::error::Error;

/// The API user id and key a signed request carries.
///
/// The values never appear in `Debug` output and cannot be read back; the
/// transport copies them into the request body only.
pub struct ApiKey {
    uid: i64,
    key: String,
}

impl ApiKey {
    /// The key of one account.
    #[must_use]
    pub fn new(uid: i64, key: impl Into<String>) -> Self {
        Self {
            uid,
            key: key.into(),
        }
    }
}

impl fmt::Debug for ApiKey {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("ApiKey")
            .field("uid", &"<redacted>")
            .field("key", &"<redacted>")
            .finish()
    }
}

/// A `POST` of a JSON object to an API endpoint.
#[derive(Clone, Debug, PartialEq)]
pub struct ApiRequest {
    /// The endpoint URL.
    pub url: String,
    /// The `Referer` header.
    pub referer: Option<String>,
    /// The `Origin` header.
    pub origin: Option<String>,
    /// The members of the JSON object, in the order they are written; the
    /// `method` member comes first.
    pub members: Vec<(String, Value)>,
    /// Whether the request is signed: `apiuid` and `apikey` follow the
    /// `method` member.
    pub signed: bool,
}

impl ApiRequest {
    /// The plan that carries the request: a `POST` that follows redirects.
    pub(crate) fn plan(&self) -> Plan {
        Plan {
            method: Method::Post,
            url: self.url.clone(),
            referer: self.referer.clone(),
            origin: self.origin.clone(),
            form: Vec::new(),
            follow_redirects: true,
            attempts: 1,
            accept: None,
        }
    }

    /// The JSON text of the body, with the key's members after `method`.
    ///
    /// # Errors
    /// [`Error::MissingCredentials`] when the request is signed and `key` is
    /// `None`.
    pub(crate) fn body(&self, key: Option<&ApiKey>) -> Result<Vec<u8>, Error> {
        let key = if self.signed {
            Some(key.ok_or(Error::MissingCredentials)?)
        } else {
            None
        };
        let mut body = String::from("{");
        for (index, (name, value)) in self.members.iter().enumerate() {
            if index != 0 {
                body.push(',');
            }
            push_member(&mut body, name, value);
            if let (true, Some(key)) = (name == "method", key) {
                body.push(',');
                push_member(&mut body, "apiuid", &Value::from(key.uid));
                body.push(',');
                push_member(&mut body, "apikey", &Value::from(key.key.as_str()));
            }
        }
        body.push('}');
        Ok(body.into_bytes())
    }
}

fn push_member(body: &mut String, name: &str, value: &Value) {
    body.push_str(&Value::from(name).to_string());
    body.push(':');
    body.push_str(&value.to_string());
}

#[cfg(test)]
mod tests;
