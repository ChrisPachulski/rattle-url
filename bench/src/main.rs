//! Fixed workloads over rattle_url. Each prints a line:
//! `<name> <iterations> <total_nanos> <checksum>`.
//!
//! The checksum depends on every result, so two compilers that built this correctly print the
//! same ones.

use std::time::Instant;

use rattle_url::Url;

const PARSES: usize = 100_000;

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

    fn add_bytes(&mut self, bytes: &[u8]) {
        for byte in bytes {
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
const TEMPLATES: [&str; 8] = [
    "https://api.catalog.example/3/items/{}?append_to_response=credits,videos&language=en-US",
    "http://streams.example:8080/live/user%20name/p@ss/{}.m3u8",
    "https://images.catalog.example/t/p/w500/poster{}.jpg",
    "HTTP://192.0.2.20:8000/library/sections/{}/all?token=abc def",
    "http://[2001:db8::{}]/feed.xml#latest",
    "https://user:secret@Example.COM:443/a/./b/../c/{}/",
    "https://www.wikidata.org/w/api.php?action=wbgetentities&ids=Q{}&props=claims|sitelinks",
    "https://m\u{fc}nchen.example/stra\u{df}e/{}",
];

fn urls() -> Vec<String> {
    let mut out: Vec<String> = Vec::with_capacity(PARSES);
    for i in 0..PARSES {
        let number = (i % 9_000 + 1_000).to_string();
        out.push(TEMPLATES[i % TEMPLATES.len()].replace("{}", number.as_str()));
    }
    out
}

fn parse(urls: &[String]) {
    let mut checksum = Checksum::new();
    let start = Instant::now();
    for text in urls {
        let url = Url::parse(text.as_str()).expect("a URL");
        checksum.add_bytes(url.as_str().as_bytes());
        checksum.add(u64::from(url.port_or_known_default().unwrap_or(0)));
        checksum.add(url.path().len() as u64);
    }
    report("url_parse", urls.len(), start, checksum);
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

fn main() {
    let urls = urls();
    parse(urls.as_slice());
    join(urls.as_slice());
    query(urls.as_slice());
}
