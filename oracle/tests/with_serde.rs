//! The feature "serde" against that of url.

use oracle_url::{Random, cases, seed};
use serde::{Deserialize, Serialize, de::DeserializeOwned};

/// The same type with the URLs and hosts of either crate.
#[derive(Serialize, Deserialize, Debug)]
struct Holder<U, H> {
    url: U,
    maybe: Option<U>,
    hosts: Vec<H>,
}
type Ours = Holder<rattle_url::Url, rattle_url::Host>;
type Real = Holder<url::Url, url::Host>;

#[derive(Default, Debug)]
struct Counts {
    taken: usize,
    refused: usize,
    /// The two parsers differ on the text. The tests in url.rs look at such with ada.
    parsed_differently: usize,
}

/// Reads `json` as both types. They take the same, refuse the same with the same words, and write the same again.
fn same<A: DeserializeOwned + Serialize, B: DeserializeOwned + Serialize>(json: &str, counts: &mut Counts) {
    let ours = serde_json::from_str::<A>(json);
    let real = serde_json::from_str::<B>(json);
    // Through a Value and through a reader the deserializer hands over the text in other ways.
    let owned = serde_json::from_str::<serde_json::Value>(json).unwrap();
    let error = |e: serde_json::Error| e.to_string();
    assert_eq!(serde_json::from_value::<A>(owned.clone()).map(drop).map_err(error), serde_json::from_value::<B>(owned).map(drop).map_err(error), "{json}");
    assert_eq!(
        serde_json::from_reader::<_, A>(json.as_bytes()).map(drop).map_err(error),
        serde_json::from_reader::<_, B>(json.as_bytes()).map(drop).map_err(error),
        "{json}"
    );
    match (ours, real) {
        (Ok(a), Ok(b)) => {
            assert_eq!(serde_json::to_string(&a).unwrap(), serde_json::to_string(&b).unwrap(), "{json}");
            // A format that isn't for people, where addresses are bytes
            let (bytes, theirs) = (bincode::serialize(&a).unwrap(), bincode::serialize(&b).unwrap());
            assert_eq!(bytes, theirs, "{json}");
            let again = bincode::deserialize::<A>(&bytes).unwrap();
            assert_eq!(serde_json::to_string(&again).unwrap(), serde_json::to_string(&a).unwrap(), "{json}");
            counts.taken += 1;
        }
        (ours, real) => {
            assert_eq!(ours.map(drop).map_err(error), real.map(drop).map_err(error), "{json}");
            counts.refused += 1;
        }
    }
}

const TEXTS: &[&str] = &[
    "https://example.com", "https://user:pass@example.com:8080/a b?c=d&e#f", "HTTP://EXAMPLE.com:80/../x", "file:///C|/x", "mailto:a@b.c",
    "http://[::1]:3/", "http://1.2.3.4/", "http://0x7f.1", "http://münchen.de/é", "data:,x", "", " ", "a", "/a", "//h", "http://", "http:///",
    "http://a b/", "http://h:99999/", "http://h:x/", "http://[::g]/", "http://1.2.3.256/", "http://%zz/", " http://h/ ", "ht\tttp://h/\n", "x:\0", "1:",
    "http://h/\"\\\u{1f600}", "http://user@/", "web://h\\x/", "http://h#\u{7f}",
];

#[test]
fn urls() {
    let (seed, cases) = (seed() ^ 7, cases(1_000_000) / 4);
    let mut random = Random::new(seed);
    let mut counts = Counts::default();
    let mut check = |text: &str| {
        let parsed = (rattle_url::Url::parse(text), url::Url::parse(text));
        let agree = match &parsed {
            (Ok(a), Ok(b)) => a.as_str() == b.as_str(),
            (Err(a), Err(b)) => a.to_string() == b.to_string(),
            _ => false,
        };
        if agree {
            same::<rattle_url::Url, url::Url>(&serde_json::to_string(text).unwrap(), &mut counts);
        } else {
            counts.parsed_differently += 1;
        }
    };
    TEXTS.iter().for_each(|text| check(text));
    for _ in 0..cases {
        let mut text: Vec<char> = random.pick(TEXTS).chars().collect();
        for _ in 0..random.below(4) {
            let at = random.below(text.len() + 1);
            if at < text.len() && random.one_in(2) {
                text.remove(at);
            } else {
                text.insert(at, *random.pick(&['a', '/', ':', '@', '.', '%', '"', '\\', ' ', '\n', '?', '#', '[', '0', 'é', '\u{1f600}']));
            }
        }
        check(&text.into_iter().collect::<String>());
    }
    println!("urls: seed {seed}, {} texts, {counts:?}", cases + TEXTS.len());
}

#[test]
fn what_is_no_text() {
    let mut counts = Counts::default();
    let values = [
        r#"null"#, r#"true"#, r#"1"#, r#"-1.5"#, r#"[]"#, r#"{}"#, r#"["http://h/"]"#, r#"{"url":"http://h/"}"#, r#""http://h/\u00e9""#, r#""\u0000""#,
        r#"{"Domain":"a"}"#, r#"{"Domain":""}"#, r#"{"Domain":"A b/"}"#, r#"{"Domain":1}"#, r#"{"Domain":null}"#, r#""Domain""#, r#"{"domain":"a"}"#,
        r#"{"Ipv4":"1.2.3.4"}"#, r#"{"Ipv4":"1.2.3"}"#, r#"{"Ipv4":[1,2,3,4]}"#, r#"{"Ipv4":16909060}"#, r#"{"Ipv6":"::1"}"#, r#"{"Ipv6":"2001:db8::ffff"}"#,
        r#"{"Ipv6":"[::1]"}"#, r#"{"Ipv6":"1.2.3.4"}"#, r#"{"Ipv7":"::1"}"#, r#"{"Ipv4":"1.2.3.4","Domain":"a"}"#, r#"{"Domain":"a","x":1}"#,
    ];
    for value in values {
        same::<rattle_url::Url, url::Url>(value, &mut counts);
        same::<rattle_url::Host, url::Host>(value, &mut counts);
        for url in [r#""http://h""#, r#""h""#, "3"] {
            same::<Ours, Real>(&format!(r#"{{"url":{url},"maybe":{value},"hosts":[{value}]}}"#), &mut counts);
            same::<Ours, Real>(&format!(r#"{{"url":{url},"maybe":null,"hosts":[{value},{value}]}}"#), &mut counts);
            same::<Ours, Real>(&format!(r#"{{"url":{url},"hosts":[]}}"#), &mut counts);
        }
    }
    println!("what_is_no_text: {counts:?}");
}

/// Hosts that were parsed. url writes them with their kind.
#[test]
fn hosts() {
    let names = ["example.com", "EXAMPLE.com", "münchen.de", "1.2.3.4", "0x7f.1", "[::1]", "[2001:db8::1]", "[::ffff:1.2.3.4]", "localhost", "a_b"];
    for name in names {
        let (a, b) = (rattle_url::Host::parse(name).unwrap(), url::Host::parse(name).unwrap());
        let (json, bytes) = (serde_json::to_string(&a).unwrap(), bincode::serialize(&a).unwrap());
        assert_eq!(json, serde_json::to_string(&b).unwrap());
        assert_eq!(bytes, bincode::serialize(&b).unwrap());
        assert_eq!(serde_json::from_str::<rattle_url::Host>(&json).unwrap(), a);
        assert_eq!(bincode::deserialize::<rattle_url::Host>(&bytes).unwrap(), a);
    }
    let (a, b) = (rattle_url::Host::Domain("borrowed"), url::Host::Domain("borrowed"));
    assert_eq!(serde_json::to_string(&a).unwrap(), serde_json::to_string(&b).unwrap());
    println!("hosts: {}", names.len() + 1);
}
