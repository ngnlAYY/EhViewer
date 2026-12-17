use super::*;

fn url(text: &str) -> Url {
    text.parse().unwrap()
}

#[test]
fn a_cookie_is_served_to_its_host_only() {
    let jar = MemoryJar::new();
    jar.store(&url("http://a.test/x"), "k=v; Path=/");
    assert_eq!(jar.stored(&url("http://a.test/y")).as_deref(), Some("k=v"));
    assert_eq!(jar.stored(&url("http://b.test/")), None);
    assert_eq!(jar.stored(&url("http://sub.a.test/")), None);
}

#[test]
fn a_domain_attribute_serves_its_subdomains() {
    let jar = MemoryJar::new();
    jar.store(&url("http://a.test/"), "k=v; Domain=.A.test");
    assert_eq!(jar.stored(&url("http://a.test/")).as_deref(), Some("k=v"));
    assert_eq!(jar.stored(&url("http://x.a.test/")).as_deref(), Some("k=v"));
    assert_eq!(jar.stored(&url("http://xa.test/")), None);
}

#[test]
fn a_name_is_replaced_and_max_age_zero_removes_it() {
    let jar = MemoryJar::new();
    let here = url("http://a.test/");
    jar.store(&here, "one=1");
    jar.store(&here, "two=2");
    jar.store(&here, "one=3");
    assert_eq!(jar.stored(&here).as_deref(), Some("two=2; one=3"));
    jar.store(&here, "two=; Max-Age=0");
    assert_eq!(jar.stored(&here).as_deref(), Some("one=3"));
}

#[test]
fn unparsable_headers_and_hosts_are_ignored() {
    let jar = MemoryJar::new();
    jar.store(&url("http://a.test/"), "$only=1");
    jar.store(&url("data:text/plain,x"), "k=v");
    assert_eq!(jar.stored(&url("http://a.test/")), None);
    assert_eq!(jar.stored(&url("data:text/plain,x")), None);
}

#[test]
fn clearing_removes_every_cookie() {
    let jar = MemoryJar::new();
    jar.store(&url("http://a.test/"), "one=1");
    jar.store(&url("http://b.test/"), "two=2");
    jar.clear();
    assert_eq!(jar.stored(&url("http://a.test/")), None);
    assert_eq!(jar.stored(&url("http://b.test/")), None);
}
