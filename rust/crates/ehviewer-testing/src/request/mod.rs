//! What the server recorded of a request.

/// One request as it arrived: header names keep their case and order.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Recorded {
    /// The method.
    pub method: String,
    /// The request target, query included.
    pub target: String,
    /// The headers, in arrival order.
    pub headers: Vec<(String, String)>,
    /// The body.
    pub body: Vec<u8>,
}

impl Recorded {
    /// The request of `head`, whose body has not been read.
    pub(crate) fn of(head: &str) -> Self {
        let mut lines = head.split("\r\n");
        let mut request = lines.next().unwrap_or_default().split(' ');
        Self {
            method: request.next().unwrap_or_default().to_owned(),
            target: request.next().unwrap_or_default().to_owned(),
            headers: lines
                .filter_map(|line| line.split_once(": "))
                .map(|(name, value)| (name.to_owned(), value.to_owned()))
                .collect(),
            body: Vec::new(),
        }
    }

    /// The first header named `name`, in any case.
    #[must_use]
    pub fn header(&self, name: &str) -> Option<&str> {
        self.headers
            .iter()
            .find(|(known, _)| known.eq_ignore_ascii_case(name))
            .map(|(_, value)| value.as_str())
    }

    /// The names of the headers among `wanted`, in arrival order.
    #[must_use]
    pub fn names_among(&self, wanted: &[&str]) -> Vec<String> {
        self.headers
            .iter()
            .map(|(name, _)| name)
            .filter(|name| wanted.iter().any(|want| want.eq_ignore_ascii_case(name)))
            .cloned()
            .collect()
    }

    /// The request target without its query.
    #[must_use]
    pub fn path(&self) -> &str {
        self.target.split('?').next().unwrap_or_default()
    }

    /// The integer value of the query parameter `name`; zero when absent or not one.
    #[must_use]
    pub fn query(&self, name: &str) -> usize {
        self.target
            .split_once('?')
            .map_or("", |(_, query)| query)
            .split('&')
            .filter_map(|pair| pair.split_once('='))
            .find(|(key, _)| *key == name)
            .and_then(|(_, value)| value.parse().ok())
            .unwrap_or(0)
    }

    /// The body as text.
    #[must_use]
    pub fn body_text(&self) -> String {
        String::from_utf8_lossy(&self.body).into_owned()
    }
}
