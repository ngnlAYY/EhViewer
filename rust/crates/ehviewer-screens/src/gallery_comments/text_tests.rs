use super::text::{plain, styled};

#[test]
fn tags_are_dropped_and_a_break_is_a_line() {
    assert_eq!(
        plain("a<br>b<br/>c <a href=\"x\">link</a><img src=x>"),
        "a\nb\nc link"
    );
    assert_eq!(plain("<B>bold</B>"), "bold");
}

#[test]
fn the_style_tags_become_the_styles_of_a_draft() {
    let draft = styled("<strong>a</strong><em>b</em><u>c</u><s>d</s><del>e</del><span>f</span>");
    assert_eq!(draft.text(), "abcdef");
    assert_eq!(draft.to_bbcode(), "[b]a[/b][i]b[/i][u]c[/u][s]de[/s]f");

    let nested = styled("<b>x<i>y</i></b>z</s><u>w");
    assert_eq!(nested.text(), "xyzw");
    assert_eq!(nested.to_bbcode(), "[b]x[i]y[/i][/b]z[u]w[/u]");
}

#[test]
fn the_decorations_of_spans_become_the_styles_of_a_draft() {
    let struck = styled("a<span style=\"text-decoration:line-through;\">b</span>c");
    assert_eq!(struck.to_bbcode(), "a[s]b[/s]c");

    let nested = styled(
        "<span style='text-decoration: underline'>a<span style=\"color:red\">b</span>c\
         </span><SPAN STYLE=\"Text-Decoration:Line-Through\">d</SPAN>e</span>",
    );
    assert_eq!(nested.text(), "abcde");
    assert_eq!(nested.to_bbcode(), "[u]abc[/u][s]d[/s]e");

    let open = styled(
        "<span data-style=\"text-decoration:underline\">a</span><span/>\
         <span style=\"text-decoration:line-through\">b",
    );
    assert_eq!(open.to_bbcode(), "a[s]b[/s]");
}

#[test]
fn entities_decode_and_a_stray_ampersand_stays() {
    assert_eq!(
        plain("&amp;&lt;&gt;&quot;&apos;&nbsp;&#65;&#x42;"),
        "&<>\"' AB"
    );
    assert_eq!(
        plain("a & b &unknown; &#xZZ; &#1114112;"),
        "a & b &unknown; &#xZZ; &#1114112;"
    );
    assert_eq!(plain("tail <b"), "tail ");
    assert_eq!(plain("&#x1F600;"), "\u{1f600}");
    assert_eq!(plain("é&amp;é"), "é&é");
    assert_eq!(plain("&amp;中中"), "&中中");
    assert_eq!(plain("&quot;中文"), "\"中文");
}
