//! The screen models: the stateful layer between the screen decisions of
//! `ehviewer-domain` and a renderer.
//!
//! The crate depends on no UI toolkit and no platform. A renderer reads
//! plain, semantic view data and sends typed actions; the host supplies its
//! runtime and platform effects through the [`Env`](env::Env) port.
//!
//! - `env`: the [`Env`](env::Env) port.
//! - `scope`: [`Scope`](scope::Scope), the work of one screen on the host's
//!   runtime, and the [`Slot`](scope::Slot) that drops the answers of
//!   superseded requests.
//! - `router`: [`Router`](router::Router), the owner of the platform's
//!   events, which hands each answer to the screen that asked.
//! - `view`: [`Changes`](view::Changes), the revision counter a renderer
//!   polls or waits on.
//! - `navigator`: [`Navigator`](navigator::Navigator), the back stack over
//!   the shell's state, and the saved stack.

pub mod env;
pub mod navigator;
pub mod router;
pub mod scope;
pub mod view;
