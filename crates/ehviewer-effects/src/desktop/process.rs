//! Running a program of the host.

use std::io::{self, Write};
use std::process::{Command as Spawn, Stdio};

use super::tools::Command;

/// Runs a [`Command`] and reports whether it succeeded.
pub trait Runner: Send + Sync {
    /// Runs `command` to its end.
    ///
    /// # Errors
    /// [`io::ErrorKind::NotFound`] when the program does not exist, any other
    /// failure to run it, or a status that is not success.
    fn run(&self, command: &Command) -> io::Result<()>;
}

/// The host's processes.
#[derive(Clone, Copy, Debug, Default)]
pub struct Process;

impl Runner for Process {
    fn run(&self, command: &Command) -> io::Result<()> {
        let mut child = Spawn::new(command.program)
            .args(&command.args)
            .stdin(if command.input.is_some() {
                Stdio::piped()
            } else {
                Stdio::null()
            })
            .stdout(Stdio::null())
            .stderr(Stdio::null())
            .spawn()?;
        if let (Some(input), Some(mut stdin)) = (&command.input, child.stdin.take()) {
            stdin.write_all(input.as_bytes())?;
        }
        if child.wait()?.success() {
            Ok(())
        } else {
            Err(io::Error::other("the program failed"))
        }
    }
}
