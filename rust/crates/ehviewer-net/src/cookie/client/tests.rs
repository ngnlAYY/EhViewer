use super::parse_client_cookies_header;
use crate::cookie::corpus;

#[test]
fn the_oracle_cases_match() {
    assert!(corpus::replay(|op| op == "client") > 0);
}

#[test]
fn a_repeated_name_keeps_its_place_among_many() {
    let pairs: Vec<_> = (0..20_000).map(|index| format!("n{index}=a;")).collect();
    let header = pairs.concat() + "n1=b";
    let cookies = parse_client_cookies_header(&header, false);
    assert_eq!(cookies.len(), 20_000);
    assert_eq!(cookies[1], ("n1".to_owned(), "b".to_owned()));
    assert_eq!(cookies[19_999], ("n19999".to_owned(), "a".to_owned()));
}
