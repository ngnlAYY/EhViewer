//! The filter screen's side of the host over memory.

use std::sync::Mutex;

use ehviewer_domain::screen::filter::{Mode, StoredFilter};

use super::lock;
use crate::env::{Failure, Filters, Work};

/// What the screen asked of the host, in order.
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) enum Call {
    Load,
    Add(Mode, String),
    Toggle(i64),
    Delete(i64),
}

/// A filter store in memory.
#[derive(Default)]
pub(crate) struct ScriptedFilters {
    pub stored: Mutex<Vec<StoredFilter>>,
    /// The failure the next operation answers with.
    pub failure: Mutex<Option<Failure>>,
    calls: Mutex<Vec<Call>>,
}

impl ScriptedFilters {
    /// The calls received, in order.
    pub(crate) fn calls(&self) -> Vec<Call> {
        lock(&self.calls).clone()
    }

    /// Stores a filter without a call.
    pub(crate) fn put(&self, id: i64, mode: Mode, text: &str, enable: bool) {
        lock(&self.stored).push(StoredFilter {
            id,
            mode,
            text: text.to_owned(),
            enable,
        });
    }

    fn answer<T: Send + 'static>(
        &self,
        call: Call,
        run: impl FnOnce(&mut Vec<StoredFilter>) -> T,
    ) -> Work<Result<T, Failure>> {
        lock(&self.calls).push(call);
        let result = lock(&self.failure)
            .take()
            .map_or_else(|| Ok(run(&mut lock(&self.stored))), Err);
        Box::pin(async move { result })
    }
}

impl Filters for ScriptedFilters {
    fn load(&self) -> Work<Result<Vec<StoredFilter>, Failure>> {
        self.answer(Call::Load, |stored| stored.clone())
    }

    fn add(&self, mode: Mode, text: String) -> Work<Result<Option<i64>, Failure>> {
        self.answer(Call::Add(mode, text.clone()), move |stored| {
            if stored
                .iter()
                .any(|filter| filter.mode == mode && filter.text == text)
            {
                return None;
            }
            let id = stored.iter().map(|filter| filter.id).max().unwrap_or(0) + 1;
            stored.push(StoredFilter {
                id,
                mode,
                text,
                enable: true,
            });
            Some(id)
        })
    }

    fn toggle(&self, id: i64) -> Work<Result<bool, Failure>> {
        self.answer(Call::Toggle(id), move |stored| {
            stored
                .iter_mut()
                .find(|filter| filter.id == id)
                .is_some_and(|filter| {
                    filter.enable = !filter.enable;
                    filter.enable
                })
        })
    }

    fn delete(&self, id: i64) -> Work<Result<(), Failure>> {
        self.answer(Call::Delete(id), move |stored| {
            stored.retain(|filter| filter.id != id);
        })
    }
}
