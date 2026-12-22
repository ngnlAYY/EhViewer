use std::io::Write;
use std::path::{Path, PathBuf};

use super::Recorder;
use crate::event::{Event, Ticket, channel};
use crate::gallery::NewImage;
use crate::language::AppLanguage;
use crate::port::{Effects, Error, Outcome, Visible};
use crate::request::{Permission, Request, Uri};
use crate::settings::Screen;

#[test]
fn requests_are_recorded_in_order() {
    let (sink, _events) = channel();
    let recorder = Recorder::new(sink);
    let copy = Request::CopyText {
        text: "a".to_owned(),
        sensitive: true,
    };
    assert_eq!(recorder.perform(copy.clone()), Ok(Outcome::Done));
    assert_eq!(
        recorder.perform(Request::OpenSettings(Screen::InternetPanel)),
        Ok(Outcome::Done)
    );
    assert_eq!(
        recorder.requests(),
        vec![copy, Request::OpenSettings(Screen::InternetPanel)]
    );
    let install = Request::InstallPackage(PathBuf::from("/cache/update.apk"));
    assert_eq!(recorder.perform(install.clone()), Ok(Outcome::Done));
    assert_eq!(recorder.requests().last(), Some(&install));
}

#[test]
fn requests_that_wait_return_tickets() {
    let (sink, mut events) = channel();
    let recorder = Recorder::new(sink);
    let mut tickets = Vec::new();
    for request in [
        Request::PickDirectory,
        Request::PickImage,
        Request::CreateDocument {
            name: "a.zip".to_owned(),
            mime: "application/zip".to_owned(),
        },
        Request::OpenDocument {
            mime: "*/*".to_owned(),
        },
        Request::Authenticate {
            title: "Unlock".to_owned(),
        },
        Request::RequestPermission(Permission::StorageWrite),
    ] {
        match recorder.perform(request) {
            Ok(Outcome::Started(ticket)) => tickets.push(ticket.number()),
            other => panic!("expected a ticket, got {other:?}"),
        }
    }
    assert_eq!(tickets, [0, 1, 2, 3, 4, 5]);
    assert_eq!(events.try_recv(), None);
}

#[test]
fn a_granted_permission_answers_at_once() {
    let (sink, mut events) = channel();
    let recorder = Recorder::new(sink);
    recorder.grant(Permission::Notifications);
    assert!(recorder.permission_granted(Permission::Notifications));
    assert!(!recorder.permission_granted(Permission::StorageWrite));
    assert_eq!(
        recorder.perform(Request::RequestPermission(Permission::Notifications)),
        Ok(Outcome::Started(Ticket::new(0)))
    );
    assert_eq!(
        events.try_recv(),
        Some(Event::PermissionAnswered {
            ticket: Ticket::new(0),
            granted: true
        })
    );
}

#[test]
fn a_failure_applies_to_requests_and_images() {
    let (sink, _events) = channel();
    let recorder = Recorder::new(sink);
    recorder.fail_with(Some(Error::NoHandler));
    assert_eq!(recorder.perform(Request::PickImage), Err(Error::NoHandler));
    let uri = Uri::new("content://x");
    let image = NewImage::new("a.png", true, Path::new("/p"), 1);
    assert_eq!(recorder.insert_image(&image), Err(Error::NoHandler));
    assert_eq!(recorder.publish_image(&uri), Err(Error::NoHandler));
    assert_eq!(recorder.delete_image(&uri), Err(Error::NoHandler));
    recorder.fail_with(None);
    assert!(recorder.publish_image(&uri).is_ok());
}

#[test]
fn queries_answer_what_they_were_given() {
    let (sink, _events) = channel();
    let recorder = Recorder::new(sink);
    assert_eq!(recorder.app_language(), AppLanguage::System);
    assert_eq!(recorder.clipboard_url(), None);
    assert!(!recorder.metered_network());
    assert!(!recorder.authentication_supported());
    assert_eq!(recorder.bars_visible(), None);
    assert_eq!(recorder.pictures_directory(), None);
    assert_eq!(recorder.app_links_unverified(), None);
    assert!(!recorder.may_install_packages());
    let visible = Visible {
        status: true,
        navigation: false,
    };
    recorder.set_language(AppLanguage::Tag("ja".to_owned()));
    recorder.set_clipboard_url(Some("https://e-hentai.org"));
    recorder.set_metered(true);
    recorder.set_authentication_supported(true);
    recorder.set_visible(Some(visible));
    recorder.set_pictures_directory(Some(PathBuf::from("/p")));
    recorder.set_app_links_unverified(Some(true));
    assert!(!recorder.may_install_packages());
    recorder.set_installable(true);
    assert!(recorder.may_install_packages());
    recorder.set_installable(false);
    assert!(!recorder.may_install_packages());
    assert_eq!(recorder.app_links_unverified(), Some(true));
    assert_eq!(recorder.app_language(), AppLanguage::Tag("ja".to_owned()));
    assert_eq!(
        recorder.clipboard_url().as_deref(),
        Some("https://e-hentai.org")
    );
    assert!(recorder.metered_network());
    assert!(recorder.authentication_supported());
    assert_eq!(recorder.bars_visible(), Some(visible));
    assert_eq!(recorder.pictures_directory(), Some(PathBuf::from("/p")));
}

#[test]
fn images_are_recorded_and_documents_are_written() {
    let (sink, _events) = channel();
    let recorder = Recorder::new(sink);
    let image = NewImage::new("a.png", true, Path::new("/p"), 1);
    let first = recorder.insert_image(&image).expect("inserted");
    let second = recorder.insert_image(&image).expect("inserted");
    assert_ne!(first, second);
    recorder.publish_image(&first).expect("published");
    recorder.delete_image(&second).expect("deleted");
    assert_eq!(recorder.inserted(), vec![image.clone(), image]);
    assert_eq!(recorder.published(), vec![first]);
    assert_eq!(recorder.deleted(), vec![second]);

    let target = Uri::new("content://doc");
    let missing = recorder.open_for_write(&target).expect_err("no file set");
    assert_eq!(missing.kind(), std::io::ErrorKind::NotFound);
    let directory = tempfile::tempdir().expect("temporary directory");
    let path = directory.path().join("doc");
    recorder.set_document_file(Some(path.clone()));
    let mut file = recorder.open_for_write(&target).expect("opened");
    file.write_all(b"page").expect("written");
    assert_eq!(std::fs::read(&path).expect("read back"), b"page");
    let mut text = String::new();
    std::io::Read::read_to_string(
        &mut recorder.open_for_read(&target).expect("opened"),
        &mut text,
    )
    .expect("read");
    assert_eq!(text, "page");
    recorder.delete_document(&target).expect("removed");
    assert!(!path.exists());
    assert_eq!(recorder.removed_documents(), vec![target.clone()]);
    let gone = recorder
        .delete_document(&target)
        .expect_err("already removed");
    assert_eq!(gone.kind(), std::io::ErrorKind::NotFound);
    assert_eq!(recorder.display_name(&target), None);
    recorder.set_display_name(Some("book.cbz"));
    assert_eq!(recorder.display_name(&target).as_deref(), Some("book.cbz"));
    recorder.set_document_file(None);
    assert_eq!(
        recorder
            .delete_document(&target)
            .expect_err("no file set")
            .kind(),
        std::io::ErrorKind::NotFound
    );
    assert_eq!(
        recorder
            .open_for_read(&target)
            .expect_err("no file set")
            .kind(),
        std::io::ErrorKind::NotFound
    );
}
