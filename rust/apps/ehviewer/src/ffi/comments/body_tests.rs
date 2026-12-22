use super::BodyRun;
use super::body::runs;

fn text(text: &str) -> BodyRun {
    BodyRun::Text {
        text: text.to_owned(),
        bold: false,
        italic: false,
        underline: false,
        strike: false,
        link: None,
    }
}

#[allow(
    clippy::fn_params_excessive_bools,
    reason = "the four decorations are the run's flags"
)]
fn styled(text: &str, bold: bool, italic: bool, underline: bool, strike: bool) -> BodyRun {
    BodyRun::Text {
        text: text.to_owned(),
        bold,
        italic,
        underline,
        strike,
        link: None,
    }
}

fn linked(text: &str, link: &str) -> BodyRun {
    BodyRun::Text {
        text: text.to_owned(),
        bold: false,
        italic: false,
        underline: false,
        strike: false,
        link: Some(link.to_owned()),
    }
}

#[test]
fn plain_text_breaks_and_entities_become_one_run() {
    assert_eq!(
        runs("a &amp; b&lt;c&gt;&quot;&apos;&nbsp;&#65;&#x42;<br>d &bogus; &"),
        [text("a & b<c>\"' AB\nd &bogus; &")]
    );
    assert_eq!(runs(""), [] as [_; 0]);
}

#[test]
fn an_entity_before_wide_characters_is_decoded() {
    assert_eq!(runs("&#039;中文"), [text("'中文")]);
    assert_eq!(runs("&quot;中文"), [text("\"中文")]);
}

#[test]
fn the_format_tags_style_what_they_wrap() {
    assert_eq!(
        runs(
            "<b>b</b><strong>s</strong><i>i</i><em>e</em><u>u</u><s>x</s><del>d</del><strike>k</strike>"
        ),
        [
            styled("bs", true, false, false, false),
            styled("ie", false, true, false, false),
            styled("u", false, false, true, false),
            styled("xdk", false, false, false, true),
        ]
    );
    assert_eq!(
        runs("<b>a<i>b</i>c</b>d"),
        [
            styled("a", true, false, false, false),
            styled("b", true, true, false, false),
            styled("c", true, false, false, false),
            text("d"),
        ]
    );
}

#[test]
fn style_declarations_style_a_span() {
    assert_eq!(
        runs(
            "<span style=\"font-weight: bold; font-style:italic; text-decoration: underline line-through; color:red\">x</span>y"
        ),
        [
            BodyRun::Text {
                text: "x".to_owned(),
                bold: true,
                italic: true,
                underline: true,
                strike: true,
                link: None,
            },
            text("y"),
        ]
    );
    assert_eq!(
        runs("<span style=\"nonsense\">a</span><span style='font-weight:700'>b</span>"),
        [text("a"), styled("b", true, false, false, false)]
    );
}

#[test]
fn links_and_images_keep_their_addresses() {
    assert_eq!(
        runs(
            "see <a href=\"https://e-hentai.org/g/1/a/?x=1&amp;y=2\">here</a>!<img src='https://i/x.png' alt=a><img alt=b><br/>"
        ),
        [
            text("see "),
            linked("here", "https://e-hentai.org/g/1/a/?x=1&y=2"),
            text("!"),
            BodyRun::Image {
                url: "https://i/x.png".to_owned(),
                link: None,
                width: 200,
                height: 300,
            },
            text("\n"),
        ]
    );
    assert_eq!(runs("<a>no target</a>"), [text("no target")]);
    assert_eq!(runs("<a href=u>x</a>"), [linked("x", "u")]);
}

#[test]
fn an_address_in_the_text_is_a_link_of_the_comment_link_grammar() {
    assert_eq!(
        runs("go https://a.b/c, then http://d.e/f中文 http://"),
        [
            text("go "),
            linked("https://a.b/c,", "https://a.b/c,"),
            text(" then "),
            linked("http://d.e/f", "http://d.e/f"),
            text("中文 http://"),
        ]
    );
}

#[test]
fn an_address_runs_through_entities_and_styles_but_not_into_a_link() {
    let address = "http://a.b/?x=1&y=2";
    assert_eq!(
        runs("http://a.b/?x=1&amp;<b></b>y=2"),
        [linked(address, address)]
    );
    assert_eq!(
        runs("http://a.b/<a href=u>c</a>"),
        [text("http://a.b/"), linked("c", "u")]
    );
}

#[test]
fn unknown_tags_are_dropped_and_a_broken_tag_ends_the_body() {
    assert_eq!(runs("<div>a</div><p>b</p></b></zz>c"), [text("abc")]);
    assert_eq!(runs("a<b"), [text("a")]);
    assert_eq!(
        runs("<span>unclosed <u>u"),
        [text("unclosed "), styled("u", false, false, true, false)]
    );
}

#[test]
fn an_image_takes_the_size_its_name_gives_and_the_link_around_it() {
    assert_eq!(
        runs(
            "<a href=\"https://e-hentai.org/g/1/a/\"><img src=\"https://e.org/a-b-1280-1810-c_200.jpg\"></a>"
        ),
        [BodyRun::Image {
            url: "https://e.org/a-b-1280-1810-c_200.jpg".to_owned(),
            link: Some("https://e-hentai.org/g/1/a/".to_owned()),
            width: 200,
            height: 283,
        }]
    );
}
