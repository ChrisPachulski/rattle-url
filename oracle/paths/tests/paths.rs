//! from_file_path, from_directory_path and to_file_path against the url crate's.

use std::ffi::OsString;
use std::path::{Path, PathBuf};

#[path = "../../src/lib.rs"]
mod shared;
use shared::{Random, cases, seed};

/// What a path can start with, on Unix and on Windows.
const STARTS: &[&str] = &[
    "", "/", "/", "//", "\\", "C:", "C:\\", "C:\\", "c:\\", "z:/", "C:a", "C", "CC:\\", "1:\\", "é:\\", "C|\\", "/C:/", "/C|/", "/C:",
    "\\\\server\\share", "\\\\server\\share\\", "//server/share/", "\\\\server\\", "\\\\server", "\\\\", "\\\\\\share\\", "\\\\server\\\\x\\",
    "\\\\localhost\\c$\\", "\\\\LOCALHOST\\c$\\", "\\\\192.168.0.1\\s\\", "\\\\0x7f.1\\s\\", "\\\\1.2.3.256\\s\\", "\\\\[::1]\\s\\", "\\\\[::g]\\s\\",
    "\\\\h\u{f6}st\\share\\", "\\\\xn--hst-sna\\share\\", "\\\\a b\\share\\", "\\\\ex%61mple\\share\\", "\\\\a%2fb\\share\\", "\\\\a_b\\C|\\", "\\\\a\\C:\\", "\\\\a\\C:",
    "\\\\c:\\share\\", "\\\\.\\a\\", "\\\\..\\a\\", "\\\\\u{ad}\\a\\", "\\\\server.\\sh are\\", "\\\\server\\..\\", "\\\\server:80\\a\\", "\\\\u@h\\a\\",
    "\\\\?\\C:\\", "\\\\?\\C:", "\\\\?\\c:\\", "\\\\?\\C:/", "\\\\?\\C:a\\", "\\\\?\\UNC\\server\\share\\", "\\\\?\\UNC\\server\\share", "\\\\?\\UNC\\server\\",
    "\\\\?\\UNC\\server", "\\\\?\\UNC\\", "\\\\?\\UNC\\\\x\\", "\\\\?\\unc\\server\\share\\", "\\\\?\\UNC\\se/rver\\sh/are\\", "\\\\?\\pictures\\", "\\\\?\\", "//?/C:/", "//?/UNC/server/share/",
    "\\\\.\\COM1", "\\\\.\\C:\\", "//./C:/", "\\??\\C:\\", "..\\", "../", ".\\", "./", "a",
];
const SEPARATORS: &[&str] = &["\\", "\\", "\\", "/", "/", "/", "\\\\", "//", "/\\", ""];
const NAMES: &[&str] = &[
    "a", "b.txt", "Program Files", "", ".", "..", "...", " ", "a ", "é", "日本", "\u{1f600}", "%41", "%2e%2E", "%2F", "%5c", "%", "%zz", "#a", "?b",
    "C:", "C|", "c:", "a:b", "x{y}", "^", "`", "\"", "<t>", "|", "[1]", "@", "&=+,;", "~$!'()", "\u{0}", "\u{7f}", "\t", "\n", "con", "nul.", "\u{ad}",
];

fn path(random: &mut Random) -> String {
    let mut out = random.pick(STARTS).to_string();
    for i in 0..random.below(5) {
        if i > 0 || random.one_in(3) {
            out.push_str(random.pick(SEPARATORS));
        }
        out.push_str(random.pick(NAMES));
    }
    if random.one_in(4) {
        out.push_str(random.pick(SEPARATORS));
    }
    if random.one_in(5) && !out.is_empty() {
        let mut chars: Vec<char> = out.chars().collect();
        let at = random.below(chars.len());
        match random.below(3) {
            0 => drop(chars.remove(at)),
            1 => chars[at] = *random.pick(&['\\', '/', ':', '?', '.', 'C', '%', ' ']),
            _ => chars.insert(at, *random.pick(&['\\', '/', ':', '?', '.', 'C', '%', ' '])),
        }
        out = chars.into_iter().collect();
    }
    out
}

const HEADS: &[&str] = &[
    "file:///", "file:///", "file:///", "file:///C:/", "file:///C:", "file:///c%3A/", "file:///c%3a", "file:///C%3A/", "file:///C|/", "file:///C%7C/",
    "file:///1:/", "file:///CC:/", "file:///%43:/", "file:///C%3b/", "file:///\u{e9}/", "file://localhost/C:/", "file://server/share/", "file://server/",
    "file://server", "file://1.2.3.4/a/", "file://[::1]/C:/", "file://h\u{f6}st/a/", "http://server/C:/", "http://localhost/C:/", "http://localhost/",
    "web:/C:/", "web:///C:/", "web://localhost/C:/", "web://h/C:/", "web:C:/", "mailto:C:/", "file:", "web:", "web:/",
];
const ESCAPED: &[&str] = &[
    "a", "b%20c", "%C3%A9", "%ff", "%f0%9f%98%80", "%C3", "%2F", "%5C", "%5c..", "%2e", "..", ".", "", "%00", "%", "%zz", "C:", "D%7C", "%3A", "x%3Fy", "+",
    "日", "a:b", "D|", "D:",
];

fn url(random: &mut Random) -> String {
    let mut out = random.pick(HEADS).to_string();
    for i in 0..random.below(5) {
        if i > 0 {
            out.push('/');
        }
        out.push_str(random.pick(ESCAPED));
    }
    out.push_str(random.pick(&["", "", "", "/", "?q/r", "#f/g"]));
    out
}

/// Everything that the two say of a URL.
macro_rules! parts {
    ($url:expr) => {{
        let url = $url;
        let segments: Option<Vec<&str>> = url.path_segments().map(|s| s.collect());
        format!("{url} {:?} {:?} {:?} {segments:?} {url:?}", url.host_str(), url.domain(), url.path())
    }};
}

#[derive(Default, Debug)]
struct Counts {
    accepted: usize,
    refused: usize,
    /// url refuses a server whose name is ASCII and has invalid punycode, and the URL Standard takes it.
    punycode: usize,
    /// Both read the file path of a URL.
    read: usize,
    /// Neither does.
    unread: usize,
    /// They read the URL itself differently, as the README says under Limits.
    other_url: usize,
}

fn compare_reading(a: &rattle_url::Url, b: &url::Url, counts: &mut Counts) {
    let (ours, real) = (a.to_file_path(), b.to_file_path());
    // As texts, since paths are equal if their components are.
    let text = |path: &Result<PathBuf, ()>| path.as_ref().map(|p| p.as_os_str().to_os_string()).map_err(|_| ());
    assert_eq!(text(&ours), text(&real), "to_file_path of {a}");
    if ours.is_ok() { counts.read += 1 } else { counts.unread += 1 }
}

fn compare_writing(path: &Path, counts: &mut Counts) {
    for (ours, real) in [
        (rattle_url::Url::from_file_path(path), url::Url::from_file_path(path)),
        (rattle_url::Url::from_directory_path(path), url::Url::from_directory_path(path)),
    ] {
        match (&ours, &real) {
            (Ok(a), Ok(b)) => {
                assert_eq!(parts!(a), parts!(b), "{path:?}");
                // What was written can be read again as the same URL, and changed.
                let (mut a2, mut b2) = (a.clone(), b.clone());
                a2.set_query(Some("q"));
                b2.set_query(Some("q"));
                assert_eq!(a2.as_str(), b2.as_str(), "{path:?}");
                counts.accepted += 1;
                compare_reading(a, b, counts);
            }
            (Err(()), Err(())) => counts.refused += 1,
            (Ok(a), Err(())) if a.host_str().is_some_and(|h| h.contains("xn--")) => counts.punycode += 1,
            _ => panic!("{path:?}: ours {ours:?}, url {real:?}"),
        }
    }
}

#[test]
fn paths_to_urls() {
    let (seed, cases) = (seed(), cases(1_000_000));
    let mut random = Random::new(seed);
    let mut counts = Counts::default();
    for (i, start) in STARTS.iter().enumerate() {
        tell(i * 50, &counts);
        compare_writing(Path::new(start), &mut counts);
        for name in NAMES {
            compare_writing(Path::new(&format!("{start}{name}")), &mut counts);
        }
    }
    for i in 0..cases {
        tell(i, &counts);
        compare_writing(Path::new(&path(&mut random)), &mut counts);
    }
    println!("paths_to_urls: seed {seed}, {cases} random paths and {}, {counts:?}", STARTS.len() * (NAMES.len() + 1));
}

#[test]
fn urls_to_paths() {
    let (seed, cases) = (seed() ^ 1, cases(1_000_000));
    let mut random = Random::new(seed);
    let mut counts = Counts::default();
    let mut compare = |text: &str| match (rattle_url::Url::parse(text), url::Url::parse(text)) {
        (Ok(a), Ok(b)) if a.as_str() == b.as_str() => compare_reading(&a, &b, &mut counts),
        _ => counts.other_url += 1,
    };
    for head in HEADS {
        compare(head);
        for name in ESCAPED {
            compare(&format!("{head}{name}"));
        }
    }
    for _ in 0..cases {
        compare(&url(&mut random));
    }
    println!("urls_to_paths: seed {seed}, {cases} random URLs and {}, {counts:?}", HEADS.len() * (ESCAPED.len() + 1));
}

/// Miri takes minutes, so it says how far it is.
fn tell(done: usize, counts: &Counts) {
    if cfg!(miri) && done % 500 == 0 {
        println!("{done} {counts:?}");
    }
}

/// Names that aren't Unicode.
#[test]
fn odd_names() {
    #[cfg(unix)]
    let names: Vec<OsString> = {
        use std::os::unix::ffi::OsStringExt;
        [&b"/a\xffb"[..], b"/\x80", b"\xff", b"/\xc3/\xa9", b"/a/\xed\xa0\x80/"].iter().map(|b| OsString::from_vec(b.to_vec())).collect()
    };
    #[cfg(windows)]
    let names: Vec<OsString> = {
        use std::os::windows::ffi::OsStringExt;
        let wide = |start: &str, odd: u16, end: &str| {
            let units: Vec<u16> = start.encode_utf16().chain([odd]).chain(end.encode_utf16()).collect();
            OsString::from_wide(&units)
        };
        vec![
            wide("C:\\a", 0xd800, "b"),
            wide("C:\\", 0xdc00, "\\x"),
            wide("\\\\ser", 0xd800, "\\share"),
            wide("\\\\server\\sh", 0xdfff, "\\x"),
            wide("\\\\?\\C:\\", 0xd800, ""),
        ]
    };
    let mut counts = Counts::default();
    for name in &names {
        compare_writing(Path::new(name), &mut counts);
    }
    println!("odd_names: {counts:?}");
}

/// The expectations of url 2.5.9's own tests for Windows, tests/unit.rs.
#[cfg(windows)]
#[test]
fn what_urls_own_tests_expect() {
    use rattle_url::{Host, Url};
    for path in ["relative", r"..\relative", r"\drive-relative", r"\\ucn\", r"\\.\some\path\file.txt"] {
        assert_eq!(Url::from_file_path(path), Err(()), "{path}");
        assert_eq!(Url::from_directory_path(path), Err(()), "{path}");
    }
    for (path, expected) in [(r"C:\foo\bar", "/C:/foo/bar"), ("C:\\foo\\ba\0r", "/C:/foo/ba%00r")] {
        let url = Url::from_file_path(path).unwrap();
        assert_eq!((url.host(), url.path()), (None, expected));
        assert_eq!(url.to_file_path(), Ok(PathBuf::from(path)));
    }
    assert_eq!(Url::parse("file:///c:/foo/ba%80r").unwrap().to_file_path(), Err(()));
    assert!(Url::from_file_path(r"\\?\C:\foo\bar").is_ok());
    assert_eq!(Url::parse("file:///C%3A/foo/bar").unwrap().to_file_path(), Ok(PathBuf::from(r"C:\foo\bar")));
    assert_eq!(Url::from_directory_path(r"C:\foo\bar").unwrap().as_str(), "file:///C:/foo/bar/");
    let url = Url::from_file_path(r"\\host\share\path\file.txt").unwrap();
    assert_eq!(url.as_str(), "file://host/share/path/file.txt");
    assert_eq!(Url::from_file_path("\\\\h\u{f6}st\\share\\path\\file.txt").unwrap().as_str(), "file://xn--hst-sna/share/path/file.txt");
    let url = Url::from_file_path(r"\\192.168.0.1\share\path\file.txt").unwrap();
    assert_eq!(url.host(), Some(Host::Ipv4(std::net::Ipv4Addr::new(192, 168, 0, 1))));
    assert_eq!(url.to_file_path(), Ok(PathBuf::from(r"\\192.168.0.1\share\path\file.txt")));
    let url = Url::from_file_path(r"\\?\UNC\host\share\path\file.txt").unwrap();
    assert_eq!(url.as_str(), "file://host/share/path/file.txt");
}
