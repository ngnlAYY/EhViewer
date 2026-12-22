use std::io;
use std::sync::Mutex;

use super::{Command, Desktop, Os, Process, Runner};
use crate::port::{Effects, Error, Outcome};
use crate::request::{Permission, Request, Uri};
use crate::settings::Screen;

struct Recording {
    commands: Mutex<Vec<Command>>,
    failure: Option<io::ErrorKind>,
}

impl Recording {
    fn new(failure: Option<io::ErrorKind>) -> Self {
        Self {
            commands: Mutex::new(Vec::new()),
            failure,
        }
    }
}

impl Runner for &Recording {
    fn run(&self, command: &Command) -> io::Result<()> {
        self.commands.lock().expect("lock").push(command.clone());
        self.failure
            .map_or(Ok(()), |kind| Err(io::Error::from(kind)))
    }
}

const WAYLAND: Os = Os::Linux {
    wayland: true,
    x11: true,
};
const X11: Os = Os::Linux {
    wayland: false,
    x11: true,
};

fn copy(text: &str) -> Request {
    Request::CopyText {
        text: text.to_owned(),
        sensitive: false,
    }
}

fn open(url: &str) -> Request {
    Request::OpenUrl(url.to_owned())
}

#[test]
fn the_system_and_display_are_read_from_the_environment() {
    let environment = |wayland: &'static str, x11: &'static str| {
        move |name: &str| match name {
            "WAYLAND_DISPLAY" => Some(wayland.to_owned()),
            "DISPLAY" => Some(x11.to_owned()),
            _ => None,
        }
    };
    assert_eq!(
        Os::detect("linux", &environment("wayland-0", ":0")),
        WAYLAND
    );
    assert_eq!(Os::detect("linux", &environment("", ":0")), X11);
    assert_eq!(
        Os::detect("linux", &|_| None),
        Os::Linux {
            wayland: false,
            x11: false
        }
    );
    assert_eq!(Os::detect("macos", &|_| None), Os::Mac);
    assert_eq!(Os::detect("windows", &|_| None), Os::Windows);
    assert_eq!(Os::detect("plan9", &|_| None), Os::Other);
}

#[test]
fn text_is_copied_by_the_display_s_program() {
    let cases = [
        (
            WAYLAND,
            Command {
                program: "wl-copy",
                args: Vec::new(),
                input: Some("hi".to_owned()),
            },
        ),
        (
            X11,
            Command {
                program: "xclip",
                args: vec!["-selection".to_owned(), "clipboard".to_owned()],
                input: Some("hi".to_owned()),
            },
        ),
        (
            Os::Mac,
            Command {
                program: "pbcopy",
                args: Vec::new(),
                input: Some("hi".to_owned()),
            },
        ),
    ];
    for (os, expected) in cases {
        let recording = Recording::new(None);
        let desktop = Desktop::new(os, &recording);
        assert_eq!(desktop.perform(copy("hi")), Ok(Outcome::Done));
        assert_eq!(*recording.commands.lock().expect("lock"), vec![expected]);
    }
}

#[test]
fn systems_without_a_clipboard_program_do_not_copy() {
    for os in [
        Os::Linux {
            wayland: false,
            x11: false,
        },
        Os::Windows,
        Os::Other,
    ] {
        let recording = Recording::new(None);
        let desktop = Desktop::new(os, &recording);
        assert_eq!(desktop.perform(copy("hi")), Err(Error::Unsupported));
        assert!(recording.commands.lock().expect("lock").is_empty());
    }
}

#[test]
fn an_address_opens_in_the_systems_opener() {
    let cases = [
        (WAYLAND, "xdg-open", vec!["https://e-hentai.org/"]),
        (Os::Mac, "open", vec!["http://e-hentai.org/"]),
        (
            Os::Windows,
            "rundll32",
            vec!["url.dll,FileProtocolHandler", "HTTPS://e-hentai.org/"],
        ),
    ];
    for (os, program, args) in cases {
        let recording = Recording::new(None);
        let desktop = Desktop::new(os, &recording);
        let url = args.last().copied().expect("an address");
        assert_eq!(desktop.perform(open(url)), Ok(Outcome::Done));
        let commands = recording.commands.lock().expect("lock");
        assert_eq!(commands.len(), 1);
        assert_eq!(commands[0].program, program);
        assert_eq!(commands[0].args, args);
        assert_eq!(commands[0].input, None);
    }
}

#[test]
fn only_web_addresses_open() {
    let recording = Recording::new(None);
    let desktop = Desktop::new(WAYLAND, &recording);
    for url in [
        "file:///etc/passwd",
        "--help",
        "javascript:alert(1)",
        "ftp://a",
    ] {
        assert_eq!(desktop.perform(open(url)), Err(Error::Unsupported), "{url}");
    }
    assert!(recording.commands.lock().expect("lock").is_empty());
    let other = Desktop::new(Os::Other, &recording);
    assert_eq!(
        other.perform(open("https://e-hentai.org")),
        Err(Error::Unsupported)
    );
}

#[test]
fn an_empty_address_does_nothing() {
    let recording = Recording::new(None);
    let desktop = Desktop::new(WAYLAND, &recording);
    assert_eq!(desktop.perform(open("")), Ok(Outcome::Done));
    assert!(recording.commands.lock().expect("lock").is_empty());
}

#[test]
fn a_missing_program_is_no_handler_and_a_failed_one_is_failed() {
    let missing = Recording::new(Some(io::ErrorKind::NotFound));
    assert_eq!(
        Desktop::new(WAYLAND, &missing).perform(open("https://e-hentai.org")),
        Err(Error::NoHandler)
    );
    let broken = Recording::new(Some(io::ErrorKind::Other));
    assert_eq!(
        Desktop::new(WAYLAND, &broken).perform(copy("hi")),
        Err(Error::Failed)
    );
}

#[test]
fn every_other_effect_is_unsupported() {
    let recording = Recording::new(None);
    let desktop = Desktop::new(WAYLAND, &recording);
    for request in [
        Request::PickDirectory,
        Request::ShareText("a".to_owned()),
        Request::QueueDownload {
            url: "https://example.org/a.zip".to_owned(),
            path: "EhViewer/a.zip".to_owned(),
        },
        Request::OpenSettings(Screen::ApplicationDetails),
        Request::KeepScreenOn(true),
        Request::InstallPackage(std::path::PathBuf::from("/tmp/update.apk")),
    ] {
        assert_eq!(desktop.perform(request), Err(Error::Unsupported));
    }
    assert!(!desktop.authentication_supported());
    assert_eq!(desktop.clipboard_url(), None);
    assert!(!desktop.metered_network());
    assert_eq!(desktop.bars_visible(), None);
    assert!(!desktop.permission_granted(Permission::Notifications));
    assert_eq!(desktop.pictures_directory(), None);
    assert_eq!(desktop.app_language(), crate::language::AppLanguage::System);
    assert_eq!(desktop.app_links_unverified(), None);
    assert!(!desktop.may_install_packages());
    let uri = Uri::new("content://x");
    assert_eq!(desktop.publish_image(&uri), Err(Error::Unsupported));
    assert_eq!(desktop.delete_image(&uri), Err(Error::Unsupported));
    let image = crate::gallery::NewImage::new("a.jpg", true, std::path::Path::new("/p"), 0);
    assert_eq!(desktop.insert_image(&image), Err(Error::Unsupported));
    assert!(desktop.open_for_write(&uri).is_err());
    assert!(desktop.open_for_read(&uri).is_err());
    assert_eq!(desktop.display_name(&uri), None);
}

#[test]
fn a_document_is_a_file_that_is_removed() {
    let directory = tempfile::tempdir().expect("temporary directory");
    let recording = Recording::new(None);
    let desktop = Desktop::new(X11, &recording);
    let path = directory.path().join("export.cbz");
    for address in [
        path.to_string_lossy().into_owned(),
        format!("file://{}", path.display()),
    ] {
        std::fs::write(&path, b"archive").expect("written");
        desktop
            .delete_document(&Uri::new(address.clone()))
            .expect("removed");
        assert!(!path.exists());
        let gone = desktop
            .delete_document(&Uri::new(address))
            .expect_err("already removed");
        assert_eq!(gone.kind(), io::ErrorKind::NotFound);
    }
}

#[test]
fn the_host_desktop_builds_from_the_environment() {
    let desktop = Desktop::host();
    assert_eq!(desktop.perform(open("")), Ok(Outcome::Done));
}

#[cfg(unix)]
#[test]
fn a_process_runs_with_input_and_reports_its_status() {
    let run = |program: &'static str, args: &[&str], input: Option<&str>| {
        Process.run(&Command {
            program,
            args: args.iter().map(|&arg| arg.to_owned()).collect(),
            input: input.map(str::to_owned),
        })
    };
    assert!(run("true", &[], None).is_ok());
    assert!(run("cat", &[], Some("text")).is_ok());
    assert!(run("sh", &["-c", "exit 3"], None).is_err());
    let missing = run("ehviewer-no-such-program", &[], None).expect_err("not found");
    assert_eq!(missing.kind(), io::ErrorKind::NotFound);
}
