//! The programs that copy text and open an address on each system.

/// The desktop system and display the programs are chosen for.
#[derive(Clone, Copy, Debug, Eq, PartialEq)]
pub enum Os {
    /// Linux with a Wayland and an X11 display, as far as the environment
    /// names them.
    Linux {
        /// A Wayland display is set.
        wayland: bool,
        /// An X11 display is set.
        x11: bool,
    },
    /// macOS.
    Mac,
    /// Windows.
    Windows,
    /// Any other system: nothing is supported.
    Other,
}

impl Os {
    /// The system named `name` (`std::env::consts::OS`); `variable` reads
    /// an environment variable.
    #[must_use]
    pub fn detect(name: &str, variable: &dyn Fn(&str) -> Option<String>) -> Self {
        let set = |key: &str| variable(key).is_some_and(|value| !value.is_empty());
        match name {
            "linux" => Self::Linux {
                wayland: set("WAYLAND_DISPLAY"),
                x11: set("DISPLAY"),
            },
            "macos" => Self::Mac,
            "windows" => Self::Windows,
            _ => Self::Other,
        }
    }
}

/// A program to run, with its arguments and what it reads on its input.
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct Command {
    /// The program's name, found on the search path.
    pub program: &'static str,
    /// The arguments.
    pub args: Vec<String>,
    /// The text written to the program's input, if any.
    pub input: Option<String>,
}

impl Command {
    fn new(program: &'static str, args: &[&str], input: Option<&str>) -> Self {
        Self {
            program,
            args: args.iter().map(|&arg| arg.to_owned()).collect(),
            input: input.map(str::to_owned),
        }
    }
}

/// The program that puts `text` on the clipboard, when the system has one.
#[must_use]
pub fn copy_text(os: Os, text: &str) -> Option<Command> {
    match os {
        Os::Linux { wayland: true, .. } => Some(Command::new("wl-copy", &[], Some(text))),
        Os::Linux { x11: true, .. } => Some(Command::new(
            "xclip",
            &["-selection", "clipboard"],
            Some(text),
        )),
        Os::Mac => Some(Command::new("pbcopy", &[], Some(text))),
        Os::Linux { .. } | Os::Windows | Os::Other => None,
    }
}

/// The program that opens `url` in the default browser: only `http` and
/// `https` addresses are opened.
#[must_use]
pub fn open_url(os: Os, url: &str) -> Option<Command> {
    let lower = url.to_ascii_lowercase();
    if !(lower.starts_with("https://") || lower.starts_with("http://")) {
        return None;
    }
    match os {
        Os::Linux { .. } => Some(Command::new("xdg-open", &[url], None)),
        Os::Mac => Some(Command::new("open", &[url], None)),
        Os::Windows => Some(Command::new(
            "rundll32",
            &["url.dll,FileProtocolHandler", url],
            None,
        )),
        Os::Other => None,
    }
}
