//! rattle_url against the url crate.

use oracle_url::{Random, cases, seed};


/// What one URL says, as one text.
fn ours(url: &rattle_url::Url) -> String {
    let pairs: Vec<(String, String)> = url
        .query_pairs()
        .map(|(k, v)| (k.into_owned(), v.into_owned()))
        .collect();
    let segments: Option<Vec<String>> = url
        .path_segments()
        .map(|s| s.map(|s| s.to_string()).collect());
    format!(
        "{url}|{}|{}|{:?}|{:?}|{:?}|{:?}|{:?}|{}|{:?}|{:?}|{}|{}|{}|{segments:?}|{pairs:?}|{}|{url:?}",
        url.scheme(),
        url.username(),
        url.password(),
        url.host_str(),
        url.domain(),
        url.port(),
        url.port_or_known_default(),
        url.path(),
        url.query(),
        url.fragment(),
        url.authority(),
        url.cannot_be_a_base(),
        url.has_host(),
        url.origin().ascii_serialization(),
    )
}

fn theirs(url: &url::Url) -> String {
    let pairs: Vec<(String, String)> = url
        .query_pairs()
        .map(|(k, v)| (k.into_owned(), v.into_owned()))
        .collect();
    let segments: Option<Vec<String>> = url
        .path_segments()
        .map(|s| s.map(|s| s.to_string()).collect());
    format!(
        "{url}|{}|{}|{:?}|{:?}|{:?}|{:?}|{:?}|{}|{:?}|{:?}|{}|{}|{}|{segments:?}|{pairs:?}|{}|{url:?}",
        url.scheme(),
        url.username(),
        url.password(),
        url.host_str(),
        url.domain(),
        url.port(),
        url.port_or_known_default(),
        url.path(),
        url.query(),
        url.fragment(),
        url.authority(),
        url.cannot_be_a_base(),
        url.has_host(),
        url.origin().ascii_serialization(),
    )
}

#[derive(Default, Debug)]
struct Counts {
    /// Both take it, and say the same about it.
    accepted: usize,
    /// Both refuse it, and give the same reason.
    refused: usize,
    /// They differ, and ada, which follows the URL Standard too, agrees with rattle_url.
    only_url_differs: usize,
}

/// What ada makes of the same text.
fn by_ada(input: &str, base: Option<&str>) -> Option<String> {
    ada_url::Url::parse(input, base).ok().map(|url| url.href().to_string())
}

type Pair = (rattle_url::Url, url::Url);

fn same(
    input: &str,
    base: Option<&str>,
    ours_: Result<rattle_url::Url, rattle_url::ParseError>,
    theirs_: Result<url::Url, url::ParseError>,
    counts: &mut Counts,
) -> Option<Pair> {
    let agree = match (&ours_, &theirs_) {
        (Ok(a), Ok(b)) => ours(a) == theirs(b),
        (Err(a), Err(b)) => a.to_string() == b.to_string(),
        _ => false,
    };
    if !agree {
        let text = ours_.as_ref().ok().map(|url| url.to_string());
        assert_eq!(text, by_ada(input, base), "{input:?} on {base:?}: ours, then ada. url says {theirs_:?}");
        counts.only_url_differs += 1;
        return None;
    }
    match (ours_, theirs_) {
        (Ok(a), Ok(b)) => {
            counts.accepted += 1;
            Some((a, b))
        }
        _ => {
            counts.refused += 1;
            None
        }
    }
}

const SCHEMES: &[&str] = &[
    "http", "http", "http", "https", "https", "https", "HTTPS", "hTTp", "ws", "ftp", "file", "data",
    "blob", "mailto", "web+demo", "javascript", "x", "1x", "ht\ttp",
];
const SLASHES: &[&str] = &["//", "//", "//", "//", "//", "/", "", "///", "\\\\", "/\\", "////", "/./"];
const USERS: &[&str] = &[
    "", "", "", "", "", "", "user@", "user:pass@", ":@", "@", ":p@", "u:@", "a@b@", "u:p:q@",
    "u%40:é @", "u'\"[]|;=:p@", "\\@", "u/@",
];
const HOSTS: &[&str] = &[
    "example.com", "EXAMPLE.com", "localhost", "127.0.0.1", "10.0.0.8", "a", "a.b.c.", ".", "..",
    "a..b", "", "[::1]", "[2001:db8::1]", "[::ffff:1.2.3.4]", "[1:2:3:4:5:6:7:8]", "[::1", "[::g]",
    "[1:2::3:0:0:4]", "0x7f.1", "0300.1", "1.2.3", "256", "4294967295", "4294967296", "1.2.3.4.5",
    "1.2.3.4.", "09.1", "0x", "a.0x", "1e3", "a.1", "xn--mnchen-3ya.de", "xn--", "xn--a", "xn--a-",
    "XN--MNCHEN-3YA.de", "münchen.de", "MÜNCHEN.de", "ｅｘａｍｐｌｅ.com", "例え。テスト", "пример.рф",
    "ß.de", "a\u{ad}b.c", "\u{2603}.net", "a_b", "-a-", "a b", "a%20b", "a%41", "%61%2ecom", "a%", "%zz",
    "a<b", "a^b", "a|b", "a\u{301}", "\u{5d0}.com", "a*b", "a'b", "a\"b", "a{b}", "a~!$&()+,;=b",
    "api.some.example", "alonglabelwithnodots", "192.168.1.20", "%F0%9F%92%A9", "%ff",
];
const PORTS: &[&str] = &[
    "", "", "", "", ":", ":80", ":443", ":8080", ":0", ":00080", ":65535", ":65536", ":99999999999",
    ":8a", ":-1", ": 80", ":8\t0",
];
const SEGMENTS: &[&str] = &[
    "a", "b", "index.html", "", "", ".", "..", "%2e", "%2E.", ".%2e", "%2e%2E", "...", "a b", "é",
    "%41", "%zz", "%", "c:", "C|", "a?b", "a#b", "a;b=c", "{x}", "a^b", "a|b", "\"q\"", "<t>", "`",
    "a\\b", "~", "'", "[1]", "@", ":", "日本", "\u{0}", "\u{7f}", "a\tb", "a\nb", "3", "movie",
];
const QUERIES: &[&str] = &[
    "", "", "", "?", "?a=1", "?a=1&b=2", "?a=%20+c", "?é=è", "?'\"<>#x", "?a?b", "?&&=&a", "?a==b",
    "?page=k&language=en-US", "?q={x}^`|\\", "?%", "?%f0%9f%92%a9&%ff", "?a=1\n&b", "? ",
];
const FRAGMENTS: &[&str] = &["", "", "", "#", "#a", "#a b`<>\"", "#é#", "#%20{}", "#a\tb", "# "];
const PADDING: &[&str] = &["", "", "", "", "", " ", "\n", "\u{0}\u{1f}", "\t \r"];

fn path(random: &mut Random, out: &mut String) {
    for _ in 0..random.below(6) {
        out.push_str(random.pick(&["/", "/", "/", "/", "\\", "//"]));
        out.push_str(random.pick(SEGMENTS));
    }
}

fn absolute(random: &mut Random) -> String {
    let mut out = String::new();
    out.push_str(random.pick(PADDING));
    out.push_str(random.pick(SCHEMES));
    out.push_str(if random.one_in(40) { "" } else { ":" });
    out.push_str(random.pick(SLASHES));
    out.push_str(random.pick(USERS));
    if random.one_in(6) {
        for i in 0..1 + random.below(4) {
            if i > 0 {
                out.push('.');
            }
            out.push_str(random.pick(HOSTS));
        }
    } else {
        out.push_str(random.pick(HOSTS));
    }
    out.push_str(random.pick(PORTS));
    path(random, &mut out);
    out.push_str(random.pick(QUERIES));
    out.push_str(random.pick(FRAGMENTS));
    out.push_str(random.pick(PADDING));
    out
}

fn relative(random: &mut Random) -> String {
    let mut out = String::new();
    match random.below(8) {
        0 => out.push_str(random.pick(&["http:", "https:", "file:", "x:", "//", "\\/", "///"])),
        1 => {
            out.push_str("//");
            out.push_str(random.pick(HOSTS));
            out.push_str(random.pick(PORTS));
        }
        2..=5 => out.push_str(random.pick(SEGMENTS)),
        _ => {}
    }
    path(random, &mut out);
    out.push_str(random.pick(QUERIES));
    out.push_str(random.pick(FRAGMENTS));
    out
}

const ODD: &[char] = &[
    ' ', '%', '/', '\\', ':', '@', '?', '#', '[', ']', '.', '&', '=', '+', '|', '^', '\'', '"', '<',
    '`', '{', '\t', '\n', '\0', 'é', 'Ж', '。', '\u{ff0e}', '中', '\u{200d}', '\u{1f4a9}', '-', '0', 'x', 'A',
];

fn mutate(random: &mut Random, text: &str) -> String {
    let mut chars: Vec<char> = text.chars().collect();
    for _ in 0..1 + random.below(3) {
        let at = random.below(chars.len() + 1);
        match random.below(4) {
            0 if at < chars.len() => {
                chars.remove(at);
            }
            1 if at < chars.len() => chars[at] = *random.pick(ODD),
            2 if at < chars.len() => {
                let c = chars[at];
                chars.insert(at, c);
            }
            _ => chars.insert(at, *random.pick(ODD)),
        }
    }
    chars.into_iter().collect()
}

fn both(input: &str, counts: &mut Counts) -> Option<Pair> {
    same(input, None, rattle_url::Url::parse(input), url::Url::parse(input), counts)
}

#[test]
fn parses() {
    let (seed, cases) = (seed(), cases(1_000_000));
    let mut random = Random::new(seed);
    let mut counts = Counts::default();
    for _ in 0..cases {
        let mut input = absolute(&mut random);
        if random.one_in(2) {
            input = mutate(&mut random, &input);
        }
        both(&input, &mut counts);
    }
    println!("parses: seed {seed}, {cases} cases, {counts:?}");
}

#[test]
fn joins() {
    let (seed, cases) = (seed(), cases(1_000_000) / 2);
    let mut random = Random::new(seed ^ 1);
    let mut counts = Counts::default();
    let (mut done, mut failed) = (0, 0);
    while done < cases {
        let text = absolute(&mut random);
        let Some((a, b)) = both(&text, &mut Counts::default()) else {
            continue;
        };
        // Without a path, url fails an assertion of its own on `..`.
        if a.path().is_empty() {
            continue;
        }
        for _ in 0..4 {
            let mut input = relative(&mut random);
            if random.one_in(3) {
                input = mutate(&mut random, &input);
            }
            // url itself fails a debug assertion on a few.
            let Ok(theirs) = std::panic::catch_unwind(|| b.join(&input)) else {
                assert_eq!(a.scheme(), "file");
                failed += 1;
                continue;
            };
            same(&input, Some(a.as_str()), a.join(&input), theirs, &mut counts);
            done += 1;
        }
    }
    println!("joins: seed {seed}, {done} cases, {counts:?}, url fails on {failed}");
    assert!(failed * 1_000 < done);
}

/// A change that the web's `URL` has too, for ada.
enum Web {
    Path(String),
    Query(Option<String>),
    Fragment(Option<String>),
    Host(Option<String>),
    Scheme(String),
    Password(Option<String>),
    /// None of those.
    Other,
}

/// What ada makes of the change, or `None` if it has no such one.
fn changed_by_ada(before: &str, change: &Web) -> Option<String> {
    let mut url = ada_url::Url::parse(before, None).ok()?;
    match change {
        Web::Path(path) => {
            let _ = url.set_pathname(Some(path));
        }
        Web::Query(query) => url.set_search(query.as_deref()),
        Web::Fragment(fragment) => url.set_hash(fragment.as_deref()),
        Web::Host(Some(host)) => {
            let _ = url.set_hostname(Some(host));
        }
        Web::Scheme(scheme) => {
            let _ = url.set_protocol(scheme);
        }
        Web::Password(password) => {
            let _ = url.set_password(password.as_deref());
        }
        Web::Host(None) | Web::Other => return None,
    }
    Some(url.href().to_string())
}

/// Applies the same change to both.
fn change(random: &mut Random, a: &mut rattle_url::Url, b: &mut url::Url) -> (String, Web) {
    let some = |random: &mut Random, texts: &[&str]| -> Option<String> {
        if random.one_in(5) {
            None
        } else {
            Some(random.pick(texts).trim_start_matches(['?', '#']).to_string())
        }
    };
    match random.below(12) {
        0 => {
            let mut text = String::new();
            path(random, &mut text);
            if random.one_in(3) {
                text = text.trim_start_matches('/').to_string();
            }
            a.set_path(&text);
            b.set_path(&text);
            (format!("set_path {text:?}"), Web::Path(text))
        }
        1 => {
            let text = some(random, QUERIES);
            a.set_query(text.as_deref());
            b.set_query(text.as_deref());
            (format!("set_query {text:?}"), Web::Query(text))
        }
        2 => {
            let text = some(random, FRAGMENTS);
            a.set_fragment(text.as_deref());
            b.set_fragment(text.as_deref());
            (format!("set_fragment {text:?}"), Web::Fragment(text))
        }
        3 => {
            let port = [None, Some(80), Some(443), Some(8080), Some(0)][random.below(5)];
            assert_eq!(a.set_port(port), b.set_port(port));
            (format!("set_port {port:?}"), Web::Other)
        }
        4 => {
            let mut text = some(random, HOSTS);
            // Without a path, url fails an assertion of its own.
            // And a path that starts with `//` would read as a host.
            if (a.path().is_empty() || a.path().starts_with("//")) && text.is_none() {
                text = Some("h".to_string());
            }
            // Without a host, url keeps a port and a user, and rattle_url refuses.
            if text.as_deref() == Some("") && (a.port().is_some() || b.authority().contains('@')) {
                text = Some("h".to_string());
            }
            // Not the hosts that only url takes.
            let probe = format!("http://{}/", text.as_deref().unwrap_or("a"));
            if rattle_url::Url::parse(&probe).is_ok() == url::Url::parse(&probe).is_ok() {
                let ours = a.set_host(text.as_deref()).map_err(|e| e.to_string());
                let theirs = b.set_host(text.as_deref()).map_err(|e| e.to_string());
                assert_eq!(ours, theirs, "set_host {text:?} on {a}");
            }
            if text.is_none() {
                // url says that the host is Some("") then. Both texts have none.
                assert_eq!(a.as_str(), b.as_str());
                *a = rattle_url::Url::parse(a.as_str()).unwrap();
                *b = url::Url::parse(b.as_str()).unwrap();
            }
            (format!("set_host {text:?}"), Web::Host(text))
        }
        5 => {
            let text = random.pick(&["", "u", "a b", "é:", "%40"]);
            assert_eq!(a.set_username(text), b.set_username(text));
            (format!("set_username {text:?}"), Web::Other)
        }
        6 => {
            let text = some(random, &["", "u", "a b", "é:@", "%40"]);
            let (ours, theirs) = (a.set_password(text.as_deref()), b.set_password(text.as_deref()));
            assert_eq!(ours, theirs);
            (format!("set_password {text:?}"), Web::Password(text))
        }
        7 => {
            let text = random.pick(SCHEMES);
            assert_eq!(a.set_scheme(text), b.set_scheme(text));
            (format!("set_scheme {text:?}"), Web::Scheme(text.to_string()))
        }
        8 => {
            let ip = [
                std::net::IpAddr::from([10, 0, 0, 1]),
                std::net::IpAddr::from([0x2001, 0xdb8, 0, 0, 1, 0, 0, 1]),
            ][random.below(2)];
            assert_eq!(a.set_ip_host(ip), b.set_ip_host(ip));
            {
                let text = if ip.is_ipv6() { format!("[{ip}]") } else { ip.to_string() };
                (format!("set_ip_host {ip}"), Web::Host(Some(text)))
            }
        }
        9 => {
            let clear = random.one_in(3);
            let count = random.below(4);
            let pairs: Vec<(&str, &str)> = (0..count)
                .map(|_| (*random.pick(SEGMENTS), *random.pick(QUERIES)))
                .collect();
            let (mut q, mut r) = (a.query_pairs_mut(), b.query_pairs_mut());
            if clear {
                q.clear();
                r.clear();
            }
            q.extend_pairs(pairs.iter().copied()).append_key_only("k ");
            r.extend_pairs(pairs.iter().copied()).append_key_only("k ");
            (format!("query_pairs_mut {clear} {pairs:?}"), Web::Other)
        }
        _ => {
            let ours = a.path_segments_mut();
            let theirs = b.path_segments_mut();
            assert_eq!(ours.is_ok(), theirs.is_ok());
            let mut what = "path_segments_mut".to_string();
            if let (Ok(mut a), Ok(mut b)) = (ours, theirs) {
                for _ in 0..random.below(4) {
                    let step = random.below(5);
                    let segment = random.pick(SEGMENTS);
                    // As above, a drive letter in a file URL.
                    let segment = segment.replace(['\t', '\n'], "");
                    match step {
                        0 => {
                            a.pop();
                            b.pop();
                        }
                        1 => {
                            a.pop_if_empty();
                            b.pop_if_empty();
                        }
                        2 if random.one_in(3) => {
                            a.clear();
                            b.clear();
                        }
                        _ => {
                            a.push(&segment);
                            b.push(&segment);
                        }
                    }
                    what.push_str(&format!(" {step} {segment:?}"));
                }
            }
            (what, Web::Other)
        }
    }
}

#[test]
fn setters() {
    let (seed, cases) = (seed(), cases(1_000_000) / 2);
    let mut random = Random::new(seed ^ 2);
    let (mut done, mut only_url_differs, mut marked) = (0, 0, 0);
    while done < cases {
        let text = absolute(&mut random);
        let Some((mut a, mut b)) = both(&text, &mut Counts::default()) else {
            continue;
        };
        for _ in 0..4 {
            let before = a.to_string();
            let (what, web) = change(&mut random, &mut a, &mut b);
            done += 1;
            // What a change leaves reads as the same URL. As in url, set_path puts a `?` or `#` into an
            // opaque path as it is, and set_host takes `localhost` in a file URL. Those don't.
            let again = rattle_url::Url::parse(a.as_str()).unwrap();
            let odd = a.cannot_be_a_base() && a.path().contains(['?', '#'])
                || a.scheme() == "file" && a.host_str() == Some("localhost");
            if odd {
                break;
            }
            assert_eq!((again.as_str(), again.path()), (a.as_str(), a.path()), "{what} on {before}");
            if ours(&a) != theirs(&b) {
                if matches!(web, Web::Other) && before.contains(":/.//") {
                    // url loses track of the `/.` before a path that starts with two slashes. ada has no
                    // such change, so only the check above holds for these.
                    marked += 1;
                    break;
                }
                let ada = changed_by_ada(&before, &web);
                assert_eq!(Some(a.to_string()), ada, "{what} on {before}: ours, then ada. url says {b}");
                only_url_differs += 1;
                break;
            }
        }
    }
    println!("setters: seed {seed}, {done} cases, only url differs on {only_url_differs}, {marked} unchecked");
    assert!(marked * 1_000 < done);
}

/// Every character alone in a name, and then names of several.
#[test]
fn international_names() {
    let mut counts = Counts::default();
    let mut known: Vec<char> = Vec::new();
    for c in '\0'..=char::MAX {
        let input = format!("http://x{c}y.com/");
        if let Some((a, _)) = both(&input, &mut counts)
            && a.host_str().is_some_and(|h| h.contains("xn--"))
        {
            known.push(c);
        }
    }
    println!("every character: {counts:?}, {} in punycode", known.len());

    let (seed, cases) = (seed(), cases(1_000_000) / 2);
    let mut random = Random::new(seed ^ 3);
    let mut counts = Counts::default();
    for _ in 0..cases {
        let near = *random.pick(&known) as u32;
        let mut name = String::new();
        for _ in 0..1 + random.below(8) {
            let c = match random.below(6) {
                0 => *random.pick(ODD),
                1 => (b'a' + random.below(26) as u8) as char,
                2 => *random.pick(&known),
                _ => char::from_u32(near + random.below(40) as u32).unwrap_or('.'),
            };
            name.push(c);
        }
        if !name.contains(['/', '\\', '?', '#', '@', ':', '[']) {
            // The same name again, as it is written in ASCII.
            if let Some((a, _)) = both(&format!("http://{name}/"), &mut counts) {
                both(&mutate(&mut random, a.as_str()).replace(' ', "a"), &mut counts);
            }
        }
    }
    println!("names: seed {seed}, {counts:?}");
}
