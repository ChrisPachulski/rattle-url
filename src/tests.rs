use super::*;

fn parse(input: &str) -> Url {
    Url::parse(input).unwrap()
}

fn text(input: &str) -> String {
    parse(input).into_string()
}

#[test]
fn parts() {
    let url = parse("HTTPS://us%20er:p:w@Example.COM:8443/a/./b/../c%20d?x=1&y=a b#frag`");
    assert_eq!(
        url.as_str(),
        "https://us%20er:p%3Aw@example.com:8443/a/c%20d?x=1&y=a%20b#frag%60"
    );
    assert_eq!(url.scheme(), "https");
    assert_eq!(url.username(), "us%20er");
    assert_eq!(url.password(), Some("p%3Aw"));
    assert_eq!(url.host_str(), Some("example.com"));
    assert_eq!(url.domain(), Some("example.com"));
    assert_eq!(url.port(), Some(8443));
    assert_eq!(url.path(), "/a/c%20d");
    assert_eq!(url.query(), Some("x=1&y=a%20b"));
    assert_eq!(url.fragment(), Some("frag%60"));
    assert_eq!(url.authority(), "us%20er:p%3Aw@example.com:8443");
    assert_eq!(
        url.origin().ascii_serialization(),
        "https://example.com:8443"
    );
}

#[test]
fn default_ports() {
    let url = parse("http://h:80");
    assert_eq!((url.as_str(), url.port()), ("http://h/", None));
    assert_eq!(url.port_or_known_default(), Some(80));
    assert_eq!(text("https://h:0443/"), "https://h/");
    assert_eq!(text("https://h:/x"), "https://h/x");
    assert_eq!(text("http://h:443/"), "http://h:443/");
    assert_eq!(Url::parse("http://h:65536/"), Err(ParseError::InvalidPort));
    assert_eq!(Url::parse("http://h:8a/"), Err(ParseError::InvalidPort));
}

#[test]
fn hosts() {
    assert_eq!(text("http://0x7f.1/"), "http://127.0.0.1/");
    assert_eq!(text("http://2130706433/"), "http://127.0.0.1/");
    assert_eq!(text("http://017700000001/"), "http://127.0.0.1/");
    assert_eq!(text("http://[0:0:0:0:0:0:0:1]/"), "http://[::1]/");
    assert_eq!(text("http://[::ffff:1.2.3.4]/"), "http://[::ffff:102:304]/");
    assert_eq!(text("http://[1:0:0:2:0:0:0:3]/"), "http://[1:0:0:2::3]/");
    assert_eq!(text("http://%41b.example/"), "http://ab.example/");
    for (input, error) in [
        ("http://", ParseError::EmptyHost),
        ("http:///", ParseError::EmptyHost),
        ("http://u@/", ParseError::EmptyHost),
        ("http://1.2.3.256/", ParseError::InvalidIpv4Address),
        ("http://1.2.3.4.5/", ParseError::InvalidIpv4Address),
        ("http://a.08/", ParseError::InvalidIpv4Address),
        ("http://[1::2::3]/", ParseError::InvalidIpv6Address),
        ("http://[::1/", ParseError::InvalidIpv6Address),
        ("http://a b/", ParseError::IdnaError),
        ("http://a%2fb/", ParseError::IdnaError),
        ("http://xn--a/", ParseError::IdnaError),
        ("nothing", ParseError::RelativeUrlWithoutBase),
    ] {
        assert_eq!(Url::parse(input), Err(error), "{input}");
    }
}

#[test]
fn joins() {
    let base = parse("http://u:p@h:81/a/b/c?q#f");
    for (input, expected) in [
        ("", "http://u:p@h:81/a/b/c?q"),
        ("d", "http://u:p@h:81/a/b/d"),
        ("./d/", "http://u:p@h:81/a/b/d/"),
        ("../d", "http://u:p@h:81/a/d"),
        ("../../../../d", "http://u:p@h:81/d"),
        ("%2E%2e/d", "http://u:p@h:81/a/d"),
        ("/d", "http://u:p@h:81/d"),
        ("//other/d", "http://other/d"),
        ("\\\\other\\d", "http://other/d"),
        ("?r", "http://u:p@h:81/a/b/c?r"),
        ("#g", "http://u:p@h:81/a/b/c?q#g"),
        ("http:d", "http://u:p@h:81/a/b/d"),
        ("https:d", "https://d/"),
        ("mailto:x@y", "mailto:x@y"),
        (" \t/d\n", "http://u:p@h:81/d"),
    ] {
        assert_eq!(base.join(input).unwrap().as_str(), expected, "{input}");
    }
    let mail = parse("mailto:x@y");
    assert!(mail.cannot_be_a_base());
    assert_eq!(
        mail.join("d"),
        Err(ParseError::RelativeUrlWithCannotBeABaseBase)
    );
}

#[test]
fn query_pairs() {
    let mut url = parse("http://h/?a=1&b=x+y%2B&&c#f");
    let pairs: Vec<(String, String)> = url
        .query_pairs()
        .map(|(k, v)| (k.into_owned(), v.into_owned()))
        .collect();
    let expected = [("a", "1"), ("b", "x y+"), ("c", "")];
    let expected: Vec<(String, String)> = expected
        .iter()
        .map(|(k, v)| (k.to_string(), v.to_string()))
        .collect();
    assert_eq!(pairs, expected);
    url.query_pairs_mut().append_pair("d e", "é&=");
    assert_eq!(url.as_str(), "http://h/?a=1&b=x+y%2B&&c&d+e=%C3%A9%26%3D#f");
    url.query_pairs_mut()
        .clear()
        .extend_pairs(expected.iter().map(|(k, v)| (k.as_str(), v.as_str())));
    assert_eq!(url.as_str(), "http://h/?a=1&b=x+y%2B&c=#f");
    url.query_pairs_mut().clear();
    assert_eq!(url.as_str(), "http://h/?#f");
}

#[test]
fn setters() {
    let mut url = parse("http://h/a?q#f");
    url.set_path("x y/../z?");
    assert_eq!(url.as_str(), "http://h/z%3F?q#f");
    url.set_query(Some("a=b c"));
    url.set_fragment(None);
    assert_eq!(url.as_str(), "http://h/z%3F?a=b%20c");
    url.set_query(None);
    assert_eq!(url.set_port(Some(81)), Ok(()));
    assert_eq!(url.set_username("me"), Ok(()));
    assert_eq!(url.set_password(Some("p@")), Ok(()));
    assert_eq!(url.set_host(Some("[::1]")), Ok(()));
    assert_eq!(url.as_str(), "http://me:p%40@[::1]:81/z%3F");
    assert_eq!(url.set_scheme("https"), Ok(()));
    assert_eq!(url.set_port(Some(443)), Ok(()));
    assert_eq!(url.set_username(""), Ok(()));
    assert_eq!(url.set_password(None), Ok(()));
    assert_eq!(url.as_str(), "https://[::1]/z%3F");
    assert_eq!(url.set_scheme("mailto"), Err(()));
}

#[test]
fn path_segments() {
    let mut url = parse("http://h/a/b/?q");
    url.path_segments_mut()
        .unwrap()
        .pop_if_empty()
        .push("c/d%")
        .push("..")
        .extend(["e", ""]);
    assert_eq!(url.as_str(), "http://h/a/b/c%2Fd%25/e/?q");
    url.path_segments_mut().unwrap().pop().pop();
    let segments: Vec<&str> = url.path_segments().unwrap().collect();
    assert_eq!(segments, ["a", "b", "c%2Fd%25"]);
    assert!(parse("data:x").path_segments_mut().is_err());
}

#[test]
fn origins() {
    assert_ne!(parse("data:x").origin(), parse("data:x").origin());
    assert_eq!(parse("data:x").origin().ascii_serialization(), "null");
    assert_eq!(
        parse("blob:https://h:444/x").origin(),
        parse("https://h:444").origin()
    );
}
