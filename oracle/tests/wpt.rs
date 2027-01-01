//! The URL tests of web-platform-tests, on rattle_url and, for comparison, on url.
//! Their files are in wpt/, as they were at the commit that NOTICE names.

use std::collections::BTreeMap;

use serde_json::Value;

/// One list of tests: which passed, and what the others said.
#[derive(Default)]
struct Run {
    passed: usize,
    failed: Vec<String>,
}

impl Run {
    fn check(&mut self, what: String, wrong: Vec<String>) {
        if wrong.is_empty() {
            self.passed += 1;
        } else {
            self.failed.push(format!("{what}: {}", wrong.join("; ")));
        }
    }

    fn total(&self) -> usize {
        self.passed + self.failed.len()
    }
}

fn load(name: &str) -> Value {
    let path = format!("{}/wpt/{name}", env!("CARGO_MANIFEST_DIR"));
    serde_json::from_str(&without_lone_surrogates(&std::fs::read_to_string(path).unwrap())).unwrap()
}

/// JSON whose strings have U+FFFD for half a surrogate pair, as the web's `URL` reads them.
fn without_lone_surrogates(json: &str) -> String {
    let half = |at: usize| -> Option<u32> {
        let digits = json.get(at..at + 6)?.strip_prefix("\\u")?;
        u32::from_str_radix(digits, 16).ok()
    };
    let mut out = String::new();
    let mut at = 0;
    while at < json.len() {
        let len = match half(at) {
            Some(0xd800..=0xdbff) if matches!(half(at + 6), Some(0xdc00..=0xdfff)) => 12,
            Some(0xd800..=0xdfff) => {
                out.push('\u{fffd}');
                at += 6;
                continue;
            }
            // An escaped backslash, which starts no other escape.
            _ if json[at..].starts_with("\\\\") => 2,
            _ => json[at..].chars().next().unwrap().len_utf8(),
        };
        out.push_str(&json[at..at + len]);
        at += len;
    }
    out
}

fn text<'a>(test: &'a Value, key: &str) -> Option<&'a str> {
    test.get(key).and_then(Value::as_str)
}

/// What encodeURIComponent does.
fn component(input: &str) -> String {
    let plain = |b: u8| b.is_ascii_alphanumeric() || b"-_.!~*'()".contains(&b);
    input.bytes().map(|b| if plain(b) { (b as char).to_string() } else { format!("%{b:02X}") }).collect()
}

macro_rules! suite {
    ($module:ident, $url:ident) => {
        mod $module {
            use super::*;
            use $url::{Url, quirks};

            fn get(url: &Url, name: &str) -> String {
                match name {
                    "href" => quirks::href(url).to_string(),
                    "origin" => quirks::origin(url),
                    "protocol" => quirks::protocol(url).to_string(),
                    "username" => quirks::username(url).to_string(),
                    "password" => quirks::password(url).to_string(),
                    "host" => quirks::host(url).to_string(),
                    "hostname" => quirks::hostname(url).to_string(),
                    "port" => quirks::port(url).to_string(),
                    "pathname" => quirks::pathname(url).to_string(),
                    "search" => quirks::search(url).to_string(),
                    "hash" => quirks::hash(url).to_string(),
                    _ => panic!("no attribute {name}"),
                }
            }

            fn set(url: &mut Url, name: &str, value: &str) {
                match name {
                    "href" => {
                        let _ = quirks::set_href(url, value);
                    }
                    "protocol" => {
                        let _ = quirks::set_protocol(url, value);
                    }
                    "username" => {
                        let _ = quirks::set_username(url, value);
                    }
                    "password" => {
                        let _ = quirks::set_password(url, value);
                    }
                    "host" => {
                        let _ = quirks::set_host(url, value);
                    }
                    "hostname" => {
                        let _ = quirks::set_hostname(url, value);
                    }
                    "port" => {
                        let _ = quirks::set_port(url, value);
                    }
                    "pathname" => quirks::set_pathname(url, value),
                    "search" => quirks::set_search(url, value),
                    "hash" => quirks::set_hash(url, value),
                    _ => panic!("no setter {name}"),
                }
            }

            fn differences(url: &Url, expected: &Value) -> Vec<String> {
                let mut wrong = Vec::new();
                for (name, value) in expected.as_object().unwrap() {
                    let known = ["input", "base", "comment", "searchParams", "relativeTo"];
                    if known.contains(&name.as_str()) {
                        continue;
                    }
                    let (is, should) = (get(url, name), value.as_str().unwrap());
                    if is != should {
                        wrong.push(format!("{name} is {is:?}, not {should:?}"));
                    }
                }
                wrong
            }

            fn parsing(file: &str) -> Run {
                let mut run = Run::default();
                for test in load(file).as_array().unwrap().iter().filter(|t| t.is_object()) {
                    let (input, base) = (text(test, "input").unwrap(), text(test, "base"));
                    let parsed = std::panic::catch_unwind(|| match base {
                        Some(base) => Url::parse(base).and_then(|base| base.join(input)),
                        None => Url::parse(input),
                    });
                    let fails = test.get("failure").is_some();
                    let wrong = match parsed {
                        Err(_) => vec!["panics".to_string()],
                        Ok(Ok(url)) if fails => vec![format!("gives {:?}", url.as_str())],
                        Ok(Err(error)) if !fails => vec![error.to_string()],
                        Ok(Err(_)) => vec![],
                        Ok(Ok(url)) => differences(&url, test),
                    };
                    run.check(format!("{input:?} on {base:?}"), wrong);
                }
                run
            }

            fn setters() -> Run {
                let mut run = Run::default();
                for (name, tests) in load("setters_tests.json").as_object().unwrap() {
                    if name == "comment" {
                        continue;
                    }
                    for test in tests.as_array().unwrap() {
                        let (href, value) = (text(test, "href").unwrap(), text(test, "new_value").unwrap());
                        let changed = std::panic::catch_unwind(|| {
                            let mut url = Url::parse(href).unwrap();
                            set(&mut url, name, value);
                            differences(&url, &test["expected"])
                        });
                        let wrong = changed.unwrap_or_else(|_| vec!["panics".to_string()]);
                        run.check(format!("{name} of {href:?} to {value:?}"), wrong);
                    }
                }
                run
            }

            fn host_is(parsed: Result<Url, $url::ParseError>, output: Option<&str>) -> Vec<String> {
                match (parsed, output) {
                    (Err(_), None) => vec![],
                    (Ok(url), Some(host)) => {
                        let wanted = format!("https://{host}/x");
                        if quirks::host(&url) == host && quirks::hostname(&url) == host && url.as_str() == wanted {
                            vec![]
                        } else {
                            vec![format!("gives {:?}, not {host:?}", url.as_str())]
                        }
                    }
                    (Ok(url), None) => vec![format!("gives {:?}", url.as_str())],
                    (Err(error), Some(_)) => vec![error.to_string()],
                }
            }

            fn names(file: &str) -> Run {
                let mut run = Run::default();
                for test in load(file).as_array().unwrap().iter().filter(|t| t.is_object()) {
                    let input = text(test, "input").unwrap();
                    // The tests themselves leave this one out.
                    if input.is_empty() {
                        continue;
                    }
                    let url = Url::parse(&format!("https://{}/x", component(input)));
                    run.check(format!("{input:?}"), host_is(url, text(test, "output")));
                }
                run
            }

            /// Three tests for each name: the parser and the setters of host and hostname.
            fn to_ascii() -> Run {
                let mut run = Run::default();
                for test in load("toascii.json").as_array().unwrap().iter().filter(|t| t.is_object()) {
                    let (input, output) = (text(test, "input").unwrap(), text(test, "output"));
                    run.check(format!("{input:?}"), host_is(Url::parse(&format!("https://{input}/x")), output));
                    for name in ["host", "hostname"] {
                        let mut url = Url::parse("https://x/x").unwrap();
                        set(&mut url, name, input);
                        run.check(format!("{name} to {input:?}"), host_is(Ok(url), Some(output.unwrap_or("x"))));
                    }
                }
                run
            }

            /// Only the part about UTF-8, which needs no other encoder.
            fn percent_encoding() -> Run {
                let mut run = Run::default();
                for test in load("percent-encoding.json").as_array().unwrap().iter().filter(|t| t.is_object()) {
                    let input = text(test, "input").unwrap();
                    let wanted = test["output"]["utf-8"].as_str().unwrap();
                    let url = Url::parse(&format!("https://doesnotmatter.invalid/?{input}#{input}")).unwrap();
                    let wrong = [url.query(), url.fragment()].into_iter().filter(|p| *p != Some(wanted));
                    run.check(format!("{input:?}"), wrong.map(|p| format!("{p:?}, not {wanted:?}")).collect());
                }
                run
            }

            pub fn all() -> BTreeMap<&'static str, Run> {
                BTreeMap::from([
                    ("1 urltestdata.json", parsing("urltestdata.json")),
                    ("2 urltestdata-javascript-only.json", parsing("urltestdata-javascript-only.json")),
                    ("3 setters_tests.json", setters()),
                    ("4 IdnaTestV2.json", names("IdnaTestV2.json")),
                    ("5 IdnaTestV2-removed.json", names("IdnaTestV2-removed.json")),
                    ("6 toascii.json", to_ascii()),
                    ("7 percent-encoding.json, UTF-8", percent_encoding()),
                ])
            }
        }
    };
}

suite!(ours, rattle_url);
suite!(theirs, url);

/// Tests that rattle_url is known to fail, and why.
const KNOWN: &[(&str, &str)] = &[];

#[test]
fn web_platform_tests() {
    let (ours, theirs) = (ours::all(), theirs::all());
    let mut unknown = Vec::new();
    let (mut passed, mut total, mut theirs_passed) = (0, 0, 0);
    for (name, run) in &ours {
        let other = &theirs[name];
        println!("WPT {name}: rattle_url {} of {}, url {} of {}", run.passed, run.total(), other.passed, other.total());
        assert_eq!(run.total(), other.total());
        assert!(run.total() > 0);
        passed += run.passed;
        theirs_passed += other.passed;
        total += run.total();
        for failure in &run.failed {
            println!("  fails {failure}");
            if !KNOWN.iter().any(|(start, _)| failure.starts_with(start)) {
                unknown.push(failure);
            }
        }
    }
    println!("WPT all: rattle_url {passed} of {total}, url {theirs_passed} of {total}");
    assert!(unknown.is_empty(), "{} unexpected failures", unknown.len());
}
