use super::*;

#[test]
fn a_text_parser_reads_non_empty_utf8_only() {
    let length = |body: &[u8]| text(|text| Ok(text.len()))(body);
    assert!(matches!(length(b"page"), Ok(4)));
    assert!(matches!(length(b""), Err(Rejection::Unparsed(_))));
    assert!(matches!(length(&[0xff, 0xfe]), Err(Rejection::Unparsed(_))));
}
