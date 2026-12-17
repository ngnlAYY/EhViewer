//! Add Favorites response parsing for the current gallery note.
//!
//! This module owns the first-textarea response grammar and its fixed entity
//! replacement; HTTP and session state stay with the caller.

use crate::gallery::Error;
use crate::text::unescape_site_entities;

const INVALID_RESPONSE: &str = "Favorite note response is invalid";

/// Returns the first note matching the textarea grammar.
///
/// Matching is case-sensitive, accepts arbitrary opening-tag attributes, permits
/// empty and multiline content, performs no trimming, and decodes exactly the seven
/// entities recognized by `unescape_site_entities` in one pass.
///
/// # Errors
///
/// Returns one fixed [`Error::Invalid`] when no complete matching textarea exists.
/// Source HTML and note contents are never copied into the error.
pub fn parse(html: &str) -> Result<String, Error> {
    let captures = regex!(r"<textarea[^>]*>([^<]*)</textarea>")
        .captures(html)
        .ok_or_else(invalid_response)?;
    Ok(unescape_site_entities(&captures[1]).into_owned())
}

fn invalid_response() -> Error {
    Error::Invalid(INVALID_RESPONSE.to_owned())
}

#[cfg(test)]
mod tests {
    use crate::gallery::Error;

    use super::{INVALID_RESPONSE, parse};
    use crate::text::{unescape, unescape_site_entities};

    #[test]
    fn preserves_the_exact_textarea_and_entity_semantics() {
        let cases = [
            ("<textarea></textarea>", ""),
            (
                "prefix<textarea id='note' rows=4>  日本語\n&amp;&lt;&gt;&quot;&#039;&nbsp;&times;&unknown;&amp;lt;  </textarea>suffix",
                "  日本語\n&<>\"' ×&unknown;&lt;  ",
            ),
            (
                "<textarea>first</textarea><textarea>second</textarea>",
                "first",
            ),
            (
                "<textarea malformed>still accepted</textarea>",
                "still accepted",
            ),
            (
                "<textarea>&apos;&#39;&#x27;</textarea>",
                "&apos;&#39;&#x27;",
            ),
        ];
        for (html, expected) in cases {
            assert_eq!(parse(html).as_deref(), Ok(expected));
        }
    }

    #[test]
    fn skips_a_nonmatching_textarea_before_a_later_complete_match() {
        assert_eq!(
            parse("<textarea>has <b>markup</b></textarea><textarea>later</textarea>").as_deref(),
            Ok("later")
        );
    }

    #[test]
    fn rejects_missing_case_changed_and_incomplete_markup_without_leaking_input() {
        let secret = "sensitive-note-body";
        for html in [
            secret,
            "<TEXTAREA>upper</TEXTAREA>",
            "<textarea>missing close",
            "<textarea>has <b>markup</b></textarea>",
            "<textarea",
        ] {
            let error = parse(html).expect_err("nonmatching textarea grammar should fail");
            assert_eq!(error, Error::Invalid(INVALID_RESPONSE.to_owned()));
            assert!(!error.to_string().contains(secret));
        }
    }

    #[test]
    fn shared_text_helpers_keep_their_distinct_entity_sets() {
        assert_eq!(
            unescape_site_entities("&amp;&lt;&gt;&quot;&#039;&nbsp;&times;&unknown;&amp;lt;"),
            "&<>\"' ×&unknown;&lt;"
        );
        assert_eq!(
            unescape("&amp;&apos;&#x41;&nbsp;&times;").expect("general XML entities should decode"),
            "&'A ×"
        );
        assert!(unescape("&unknown;").is_err());
    }
}
