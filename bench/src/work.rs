//! Fixed workloads. Each prints a line: `<name> <iterations> <total_nanos> <checksum>`.
//!
//! The checksum depends on every result, so two builds that do this correctly print the same one. Here
//! `rattle_url` is the library, or, in original/, the crate `url` under that name.

use std::time::Instant;

use rattle_url::Url;

/// What the crates name differently.
pub struct Names {
    pub encode_path: fn(&str) -> String,
    pub decode: fn(&str) -> Vec<u8>,
}

const PARSES: usize = 200_000;

/// FNV-1a.
struct Checksum {
    state: u64,
}

impl Checksum {
    fn new() -> Checksum {
        Checksum {
            state: 0xcbf2_9ce4_8422_2325,
        }
    }

    /// A sample of the bytes, so that the time is the library's.
    fn add_bytes(&mut self, bytes: &[u8]) {
        self.add(bytes.len() as u64);
        for byte in bytes.iter().step_by(7) {
            self.state = (self.state ^ u64::from(*byte)).wrapping_mul(0x0000_0100_0000_01b3);
        }
    }

    fn add(&mut self, value: u64) {
        self.state = (self.state.rotate_left(23) ^ value).wrapping_mul(0x9e37_79b9_7f4a_7c15);
    }
}

fn report(name: &str, iterations: usize, start: Instant, checksum: Checksum) {
    println!(
        "{name} {iterations} {} {:016x}",
        start.elapsed().as_nanos(),
        checksum.state
    );
}

/// APIs, playlists, images and what users type.
const TEMPLATES: [&str; 7] = [
    "https://api.catalog.example/3/items/{}?append_to_response=credits,videos&language=en-US",
    "http://streams.example:8080/live/user%20name/p@ss/{}.m3u8",
    "https://images.catalog.example/t/p/w500/poster{}.jpg",
    "HTTP://192.0.2.20:8000/library/sections/{}/all?token=abc def",
    "http://[2001:db8::{}]/feed.xml#latest",
    "https://user:secret@Example.COM:443/a/./b/../c/{}/",
    "https://www.wikidata.org/w/api.php?action=wbgetentities&ids=Q{}&props=claims|sitelinks",
];

/// Only names, lower-case schemes and plain paths, which every rival can read too.
const PLAIN: [&str; 2] = [TEMPLATES[0], TEMPLATES[2]];

const INTERNATIONAL: [&str; 5] = [
    "https://m\u{fc}nchen.example/stra\u{df}e/{}",
    "https://\u{4f8b}\u{3048}\u{3002}\u{30c6}\u{30b9}\u{30c8}/{}",
    "https://\u{43f}\u{440}\u{438}\u{43c}\u{435}\u{440}.\u{440}\u{444}/{}",
    "https://\u{645}\u{648}\u{642}\u{639}.\u{645}\u{635}\u{631}/{}",
    "https://\u{b0}\u{1ec7}t-nam.e\u{301}xample/{}",
];

fn urls(templates: &[&str]) -> Vec<String> {
    let mut out: Vec<String> = Vec::with_capacity(PARSES);
    for i in 0..PARSES {
        let number = (i % 9_000 + 1_000).to_string();
        out.push(templates[i % templates.len()].replace("{}", number.as_str()));
    }
    out
}

fn parse(name: &str, urls: &[String]) {
    let mut checksum = Checksum::new();
    let start = Instant::now();
    for text in urls {
        match Url::parse(text.as_str()) {
            Ok(url) => {
                checksum.add_bytes(url.as_str().as_bytes());
                checksum.add(u64::from(url.port_or_known_default().unwrap_or(0)));
                checksum.add(url.path().len() as u64);
            }
            Err(_) => checksum.add(1),
        }
    }
    report(name, urls.len(), start, checksum);
}

fn join(urls: &[String]) {
    let base = Url::parse("https://example.com/a/b/c?q=1").expect("a URL");
    let mut checksum = Checksum::new();
    let start = Instant::now();
    for text in urls {
        // The part after the host, as in a relative redirect or a playlist's line.
        let from = text.rfind('/').unwrap_or(0);
        let url = base.join(&text[from + 1..]).expect("a URL");
        checksum.add_bytes(url.as_str().as_bytes());
    }
    report("url_join", urls.len(), start, checksum);
}

fn query(urls: &[String]) {
    let mut checksum = Checksum::new();
    let start = Instant::now();
    for text in urls {
        let mut url = Url::parse("https://api.example/search?page=1").expect("a URL");
        url.query_pairs_mut()
            .append_pair("url", text.as_str())
            .append_pair("language", "en-US");
        for (name, value) in url.query_pairs() {
            checksum.add_bytes(name.as_bytes());
            checksum.add_bytes(value.as_bytes());
        }
        checksum.add(url.as_str().len() as u64);
    }
    report("url_query", urls.len(), start, checksum);
}

fn percent(names: &Names) {
    const TIMES: usize = 200;
    let mut text = String::new();
    for i in 0..4_000 {
        text.push_str(["plain-words/", "caf\u{e9} ", "100%25 ", "\u{65e5}\u{672c}", "a\"b<c>", "0123456789"][i % 6]);
    }
    let encoded = (names.encode_path)(text.as_str());
    both(names, "percent_encode", "percent_decode", TIMES, text.as_str(), encoded.as_str());
    // A text that has nothing to change.
    let plain = "plain-words/0123456789".repeat(1_000);
    both(names, "percent_encode_plain", "percent_decode_plain", TIMES, plain.as_str(), plain.as_str());
}

fn both(names: &Names, encodes: &str, decodes: &str, times: usize, text: &str, encoded: &str) {
    let mut checksum = Checksum::new();
    let start = Instant::now();
    for _ in 0..times {
        checksum.add_bytes((names.encode_path)(text).as_bytes());
    }
    report(encodes, times, start, checksum);
    let mut checksum = Checksum::new();
    let start = Instant::now();
    for _ in 0..times {
        checksum.add_bytes((names.decode)(encoded).as_slice());
    }
    report(decodes, times, start, checksum);
}

pub fn run(names: &Names) {
    let plain = urls(&TEMPLATES);
    parse("url_parse", plain.as_slice());
    parse("url_parse_plain", urls(&PLAIN).as_slice());
    parse("url_parse_international", urls(&INTERNATIONAL).as_slice());
    join(plain.as_slice());
    query(plain.as_slice());
    percent(names);
}
