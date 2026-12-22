use super::Error;

#[test]
fn display_describes_every_failure_class() {
    let cases = [
        (Error::NoHits, "no galleries matched"),
        (Error::NoWatched, "no watched galleries matched"),
        (Error::NoHathClient, "no H@H client is configured"),
        (Error::InsufficientFunds, "insufficient funds"),
        (Error::NeedLogin, "sign-in is required"),
        (
            Error::GalleryUnavailable("gone".into()),
            "gallery unavailable: gone",
        ),
        (
            Error::IpBanned("blocked".into()),
            "IP address banned: blocked",
        ),
        (Error::invalid("bad"), "bad"),
        (
            tl::ParseError::InvalidLength.into(),
            "response HTML is too long",
        ),
    ];
    for (error, text) in cases {
        assert_eq!(error.to_string(), text);
    }
}
