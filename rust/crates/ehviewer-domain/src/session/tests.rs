use super::{Action, Cause, Failure, GallerySite, Response, classify_failure};

#[test]
fn challenge_and_empty_body_win_before_every_other_failure() {
    let mut response = failure_response();
    response.cf_mitigated = Some("challenge".to_owned());
    response.empty_body = true;
    response.http_status = 503;
    response.failure = Some(Failure::GalleryUnavailable("removed".to_owned()));
    assert_eq!(classify_failure(&response), Action::CloudflareChallenge);

    for other in [None, Some("managed"), Some("Challenge"), Some("")] {
        response.cf_mitigated = other.map(str::to_owned);
        assert_eq!(
            classify_failure(&response),
            Action::EmptyBodyIpBanned {
                site: GallerySite::Public,
            }
        );
    }
    for host in ["forums.e-hentai.org", "api.e-hentai.org", "EXHENTAI.ORG"] {
        response.host = host.to_owned();
        assert_eq!(
            classify_failure(&response),
            Action::EmptyBodyIpBanned {
                site: GallerySite::Public,
            }
        );
    }
    response.host = "exhentai.org".to_owned();
    assert_eq!(
        classify_failure(&response),
        Action::EmptyBodyIpBanned {
            site: GallerySite::ExHentai,
        }
    );
}

#[test]
fn gallery_unavailable_wins_before_http_status_but_other_errors_do_not() {
    let mut response = failure_response();
    response.http_status = 404;
    response.failure = Some(Failure::GalleryUnavailable("removed".to_owned()));
    assert_eq!(
        classify_failure(&response),
        Action::Report(Failure::GalleryUnavailable("removed".to_owned()))
    );

    response.failure = Some(Failure::NeedLogin);
    for status in [100, 199, 300, 302, 404, 503] {
        response.http_status = status;
        assert_eq!(classify_failure(&response), Action::HttpStatus);
    }
    for status in [200, 204, 299] {
        response.http_status = status;
        assert_eq!(
            classify_failure(&response),
            Action::Report(Failure::NeedLogin)
        );
    }
}

#[test]
fn successful_status_preserves_every_typed_failure() {
    let errors = [
        Failure::NoHits,
        Failure::NoWatched,
        Failure::NeedLogin,
        Failure::NoHathClient,
        Failure::InsufficientFunds,
        Failure::GalleryUnavailable("unavailable".to_owned()),
        Failure::IpBanned("banned".to_owned()),
        Failure::Other("failed".to_owned()),
    ];

    for error in errors {
        let mut response = failure_response();
        response.failure = Some(error.clone());
        assert_eq!(classify_failure(&response), Action::Report(error));
    }
}

#[test]
fn parse_and_unknown_failures_fall_through_to_their_decisions() {
    let mut response = failure_response();
    response.cause = Cause::Parse;
    assert_eq!(classify_failure(&response), Action::ParseFailure);

    response.cause = Cause::Other;
    assert_eq!(classify_failure(&response), Action::Rethrow);
}

fn failure_response() -> Response {
    Response {
        host: "e-hentai.org".to_owned(),
        cf_mitigated: None,
        empty_body: false,
        failure: None,
        http_status: 200,
        cause: Cause::Other,
    }
}

#[test]
fn every_failure_shape_gets_its_decision() {
    let case = |host: &str, cf: Option<&str>, empty_body, failure, http_status, cause| Response {
        host: host.to_owned(),
        cf_mitigated: cf.map(str::to_owned),
        empty_body,
        failure,
        http_status,
        cause,
    };
    let other = Cause::Other;
    let e = "e-hentai.org";
    let cases = [
        (
            case(e, Some("challenge"), true, None, 403, other),
            Action::CloudflareChallenge,
        ),
        (
            case(e, Some("managed"), false, None, 200, other),
            Action::Rethrow,
        ),
        (
            case(e, None, true, None, 200, other),
            Action::EmptyBodyIpBanned {
                site: GallerySite::Public,
            },
        ),
        (
            case("forums.e-hentai.org", None, true, None, 200, other),
            Action::EmptyBodyIpBanned {
                site: GallerySite::Public,
            },
        ),
        (
            case("exhentai.org", None, true, None, 200, other),
            Action::EmptyBodyIpBanned {
                site: GallerySite::ExHentai,
            },
        ),
        (
            case(
                e,
                None,
                false,
                Some(Failure::GalleryUnavailable("removed".to_owned())),
                404,
                other,
            ),
            Action::Report(Failure::GalleryUnavailable("removed".to_owned())),
        ),
        (
            case(e, None, false, Some(Failure::NeedLogin), 503, other),
            Action::HttpStatus,
        ),
        (case(e, None, false, None, 302, other), Action::HttpStatus),
        (
            case(e, None, false, Some(Failure::NoHits), 200, other),
            Action::Report(Failure::NoHits),
        ),
        (
            case(e, None, false, None, 299, Cause::Parse),
            Action::ParseFailure,
        ),
        (case(e, None, false, None, 200, other), Action::Rethrow),
    ];
    for (response, decision) in cases {
        assert_eq!(classify_failure(&response), decision, "{response:?}");
    }
}

#[test]
fn every_failure_has_its_own_message() {
    let messages: Vec<String> = [
        Failure::NoHits,
        Failure::NoWatched,
        Failure::NeedLogin,
        Failure::NoHathClient,
        Failure::InsufficientFunds,
        Failure::GalleryUnavailable("removed".to_owned()),
        Failure::IpBanned("until tomorrow".to_owned()),
        Failure::Other("unexpected".to_owned()),
    ]
    .iter()
    .map(ToString::to_string)
    .collect();
    assert_eq!(
        messages,
        [
            "no matching galleries",
            "no matching watched galleries",
            "sign-in required",
            "no H@H client configured",
            "insufficient funds",
            "gallery unavailable: removed",
            "IP address banned: until tomorrow",
            "unexpected",
        ]
    );
}

#[test]
fn each_site_has_its_own_host_and_pages() {
    assert_eq!(GallerySite::Public.host(), "e-hentai.org");
    assert_eq!(GallerySite::ExHentai.host(), "exhentai.org");
    assert_eq!(GallerySite::Public.origin(), "https://e-hentai.org");
    assert_eq!(GallerySite::ExHentai.origin(), "https://exhentai.org");
    assert_eq!(
        GallerySite::Public.user_config_url(),
        "https://e-hentai.org/uconfig.php"
    );
    assert_eq!(
        GallerySite::ExHentai.my_tags_url(),
        "https://exhentai.org/mytags"
    );
}

#[test]
fn the_setting_value_one_is_exhentai_and_any_other_the_public_site() {
    assert_eq!(GallerySite::from_setting(0), GallerySite::Public);
    assert_eq!(GallerySite::from_setting(1), GallerySite::ExHentai);
    assert_eq!(GallerySite::from_setting(7), GallerySite::Public);
    assert_eq!(GallerySite::Public.setting_value(), 0);
    assert_eq!(GallerySite::ExHentai.setting_value(), 1);
}
