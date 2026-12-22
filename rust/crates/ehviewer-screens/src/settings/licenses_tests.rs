use ehviewer_effects::port::Error;
use ehviewer_effects::request::Request;
use ehviewer_i18n::Str;
use ehviewer_locks::Locked;

use super::licenses::LicensesModel;
use super::support::context;
use crate::env::{Failure, Library};
use crate::navigator::{Answer, Command, Model, Saved};
use crate::testing::Host;

fn library(name: &str, website: Option<&str>) -> Library {
    Library {
        name: name.to_owned(),
        version: "1.2.3".to_owned(),
        licenses: vec!["MIT".to_owned(), "Apache-2.0".to_owned()],
        website: website.map(str::to_owned),
    }
}

#[tokio::test(start_paused = true)]
async fn the_page_lists_the_hosts_libraries_and_opens_their_websites() {
    let host = Host::new();
    *host.libraries.libraries.locked() = vec![
        library("alpha", Some("https://alpha.test")),
        library("beta", None),
    ];
    let mut model = LicensesModel::new(&context(&host));
    assert_eq!(model.libraries().len(), 2);
    assert_eq!(model.libraries()[0].name, "alpha");
    assert_eq!(model.saved(), Saved::Blank);

    model.open(1);
    model.open(7);
    assert_eq!(model.pump(), [] as [_; 0]);
    model.open(0);
    model.answered(0, Answer::Done);
    assert_eq!(
        model.pump(),
        [Command::Platform {
            request: Request::OpenUrl("https://alpha.test".to_owned()),
            tag: 0
        }]
    );
}

#[tokio::test(start_paused = true)]
async fn a_link_without_a_browser_says_so_until_read() {
    let mut model = LicensesModel::new(&context(&Host::new()));
    model.answered(0, Answer::Failed(Error::NoHandler));
    assert_eq!(
        model.notice(),
        Some(&Failure::keyed(Str::NoBrowserInstalled))
    );
    model.dismiss_notice();
    assert_eq!(model.notice(), None);
}
