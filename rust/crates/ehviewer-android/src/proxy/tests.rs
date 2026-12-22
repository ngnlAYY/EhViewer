use super::*;

#[test]
fn the_selector_is_asked_about_the_origin_only() {
    let url = "https://user@e-hentai.org:443/g/1/t/?p=2".parse().unwrap();
    assert_eq!(query(&url), "https://e-hentai.org/");
    let url = "http://[::1]:8080/a b".parse().unwrap();
    assert_eq!(query(&url), "http://[::1]:8080/");
}

#[test]
fn an_http_answer_is_the_proxy() {
    for (host, port, proxy) in [
        ("proxy.lan", 3128, "http://proxy.lan:3128/"),
        ("10.0.0.2", 80, "http://10.0.0.2/"),
        ("::1", 8888, "http://[::1]:8888/"),
        ("[fe80::2]", 8888, "http://[fe80::2]:8888/"),
    ] {
        let found = http_proxy("HTTP", host, port).map(String::from);
        assert_eq!(found.as_deref(), Some(proxy), "{host}:{port}");
    }
}

#[test]
fn other_answers_connect_directly() {
    for (kind, host, port) in [
        ("DIRECT", "proxy.lan", 3128),
        ("SOCKS", "proxy.lan", 1080),
        ("HTTP", "", 3128),
        ("HTTP", "proxy.lan", 0),
        ("HTTP", "proxy.lan", -1),
        ("HTTP", "proxy.lan", 65_536),
        ("HTTP", "not a host", 3128),
    ] {
        assert_eq!(http_proxy(kind, host, port), None, "{kind} {host}:{port}");
    }
}
