use super::*;

#[test]
fn the_methods_map_to_the_client_methods() {
    assert_eq!(reqwest_method(Method::Get), reqwest::Method::GET);
    assert_eq!(reqwest_method(Method::Post), reqwest::Method::POST);
}
