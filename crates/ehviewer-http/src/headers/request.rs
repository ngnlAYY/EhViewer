//! The ordered header list of one request.

use ehviewer_net::http_defaults::{HeaderEdit, HeaderOp};

/// A request's headers in send order.
///
/// A name keeps one position: values added under a known name follow its
/// existing values, and [`HeaderOp::Replace`] moves the name to the end.
#[derive(Clone, Debug, Default, Eq, PartialEq)]
pub struct RequestHeaders(Vec<(String, Vec<String>)>);

impl RequestHeaders {
    fn position(&self, name: &str) -> Option<usize> {
        self.0
            .iter()
            .position(|(known, _)| known.eq_ignore_ascii_case(name))
    }

    /// Adds `value` under `name`.
    pub fn append(&mut self, name: &str, value: &str) {
        match self.position(name) {
            Some(index) => self.0[index].1.push(value.to_owned()),
            None => self.0.push((name.to_owned(), vec![value.to_owned()])),
        }
    }

    /// Removes `name`.
    pub fn remove(&mut self, name: &str) {
        if let Some(index) = self.position(name) {
            self.0.remove(index);
        }
    }

    /// Whether `name` has a value.
    #[must_use]
    pub fn contains(&self, name: &str) -> bool {
        self.position(name).is_some()
    }

    /// The values of `name`, or `None` when it has none.
    #[must_use]
    pub fn values(&self, name: &str) -> Option<&[String]> {
        self.position(name).map(|index| self.0[index].1.as_slice())
    }

    /// Applies one edit of [`ehviewer_net::http_defaults`].
    pub fn apply(&mut self, edit: &HeaderEdit) {
        match edit.op {
            HeaderOp::Append => self.append_all(edit),
            HeaderOp::Replace => {
                self.remove(&edit.name);
                self.append_all(edit);
            }
            HeaderOp::Set => self.set(&edit.name, edit.values.first().map(String::as_str)),
        }
    }

    fn append_all(&mut self, edit: &HeaderEdit) {
        for value in &edit.values {
            self.append(&edit.name, value);
        }
    }

    /// Sets `name` to the one `value`, in place or at the end.
    pub fn set(&mut self, name: &str, value: Option<&str>) {
        match (self.position(name), value) {
            (Some(index), Some(value)) => self.0[index].1 = vec![value.to_owned()],
            (Some(_), None) => self.remove(name),
            (None, Some(value)) => self.append(name, value),
            (None, None) => {}
        }
    }

    /// Every name and value in send order; a name's values follow each other.
    pub fn pairs(&self) -> impl Iterator<Item = (&str, &str)> {
        self.0.iter().flat_map(|(name, values)| {
            values
                .iter()
                .map(move |value| (name.as_str(), value.as_str()))
        })
    }
}

#[cfg(test)]
mod tests;
