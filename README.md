<h1 align="center">rattle_url</h1>

<p align="center">
  <em>One string, and where each of its parts starts and ends.</em>
</p>

<p align="center">
  <img src="https://img.shields.io/badge/license-MIT%20AND%20Unicode--3.0-111111?style=flat-square" alt="License: MIT AND Unicode-3.0">
  <img src="https://img.shields.io/badge/dependencies-none%20by%20default-111111?style=flat-square" alt="Dependencies: none by default">
  <img src="https://img.shields.io/badge/Rattle%20build-parser%20proved%20total-111111?style=flat-square" alt="Rattle build: the parser is proved to end and not to panic">
</p>

`https:/Example.COM:443/a/../b` looks broken. By the WHATWG rules it still reads as `https://example.com/b`.

`rattle_url` reads and changes URLs by the [URL Standard](https://url.spec.whatwg.org/), for
[Rattle](https://github.com/anthropics/rattle) and Rust, with no dependencies unless you ask for serde. It has the names of
[url](https://github.com/servo/rust-url) 2.5.9. Its parser is proved to end and not to panic, whatever the input.

## Features

- **The URL Standard as of December 2026.** All 4,238 of the web-platform-tests in `oracle/wpt/` pass. url 2.5.9 passes 3,380
  of them.
- **The names of url.** `Url::parse`, `join`, `query_pairs`, `path_segments_mut`, `make_relative`, `from_file_path`,
  `Position`, `ParseOptions`, `quirks` and the rest are called what they are called there.
- **International host names** by the rules of UTS #46, in every script: normal form C, punycode, joiners, and names
  that are written from right to left.
- **File paths** of Unix and Windows: drive letters, network paths and `\\?\` prefixes. Nothing was run on Windows itself,
  see [What was tested](#what-was-tested).
- **serde**, by a cargo feature that is off by default: `Url` and `Host` are written and read as url does it.
- **Changes are escaped.** `query_pairs_mut` and the setters for the user, path, query and fragment escape what they write.
- **Proved.** [Proof status](#proof-status) quotes the contracts.

## Quick start

With Bazel, in your `MODULE.bazel`:

```starlark
bazel_dep(name = "rattle")
local_path_override(module_name = "rattle", path = "/path/to/rattle/rattle")

bazel_dep(name = "rattle_url")
git_override(
    module_name = "rattle_url",
    remote = "https://github.com/ChrisPachulski/rattle-url.git",
    branch = "main",  # or pin it: commit = "..."
)
```

and `"@rattle_url//:rattle_url"` in the `deps` of your crate. `rattle` is the `rattle/` folder of a checkout of
[Rattle](https://github.com/anthropics/rattle) whose compiler is built; to build here, set its path in this repository's
`MODULE.bazel` too.

With cargo (Rust 2024 edition; tested with 1.96): `rattle_url = { git = "https://github.com/ChrisPachulski/rattle-url" }`.

For `Serialize` and `Deserialize`, add `features = ["serde"]`. That brings in the crates
serde and serde_derive, and it is for cargo only. Rattle has no serde, so the Bazel build has no such feature.

```rust
use rattle_url::Url;

let base = Url::parse("https://example.com/a/b?page=1").unwrap();
let mut url = base.join("../c d").unwrap();
url.query_pairs_mut().append_pair("q", "x&y");
assert_eq!(url.as_str(), "https://example.com/c%20d?q=x%26y");
```

## How it works

A `Url` is the text itself and the places where its parts start and end. Reading a part is taking a slice. All of that is
in `core/`, in Rattle with contracts. `src/` is the API around it. Cargo can't read Rattle, so `core/twin/` has the same
code as Rust: a program takes the contracts out, and a check says whether it is up to date.

```mermaid
%%{init: {"flowchart": {"defaultRenderer": "elk"}} }%%
flowchart TD
    text[/"Url::parse(text)"/] --> parser["core: parse::parse"]
    rel[/"base.join(text)"/] -->|"with the base's parts"| parser
    parser --> path["path::parse_path"]
    parser --> host["host::parse"]
    host -->|"names"| idna["idna::write_ascii, with the tables of Unicode"]
    host -->|"in brackets"| v6["an IPv6 address"]
    idna -->|"ends in a number"| v4["an IPv4 address"]
    path --> url(["core: Url, one text and its offsets"])
    idna --> url
    v4 --> url
    v6 --> url
    url --> api(["rattle_url::Url"])
    class text,rel source
    class parser,path,host,idna,v4,v6 step
    class url,api output
    classDef source fill:#2a4858,stroke:#00f0ff,color:#e0e0e0
    classDef step fill:#1a1a2a,stroke:#8888cc,color:#c0c0c0
    classDef output fill:#1a3a2a,stroke:#00ff88,color:#e0e0e0
```

## Proof status

`bazel build //core:rattle_url_core` checks the proof, with Rattle at commit `3237c149`, no axioms and nothing left out.
It says this of every function in `core/`, so of parsing, joining, every setter, IDNA and forms:

- **It ends and doesn't panic**, for every input: each one is `#[total]`. Running out of memory or stack is the exception.
- **Offsets are in order and inside the text**, and stand at the marks that they are named for. This is an invariant of the
  type, so it holds after parsing and after every change:

  ```
  ghost ascii: { specs.is_ascii text ≡ true },
  ghost marks: { specs.Marks text scheme_end path_end query_end },
  ghost ordered: { specs.Ordered scheme_end username_end host_start host_end path_start path_end query_end (length text) },
  ```
- **Percent-encoding is its definition, and decoding undoes it**, for every text and set:

  ```
  ensures text { out.new ≡ out.old ++ specs.encode escaped.now input.now }
  ensures round_trip {
      get_or escaped.now 37 true ≡ true → specs.decode false (specs.encode escaped.now input.now) ≡ input.now
  }
  ```

  37 is `%`. A set without it, such as the path's, can't give `%41` back.
- **Forms are parsed by their definition**, and what is written reads as the same pairs:

  ```
  pub fn parse(input: &[u8]) -> Vec<(Vec<u8>, Vec<u8>)>        ensures { result ≡ specs.parse input.now }
  pub fn serialize(pairs: &[(Vec<u8>, Vec<u8>)]) -> Vec<u8>    ensures round_trip { specs.parse result ≡ pairs.now }
  ```

The definitions are in `core/specs/Lib.antt`.

**Not proved:** that the parser does what the Standard says, or that IDNA does. Only tests say so. The tables of Unicode are
data, and the proof holds whatever is in them. Of `src/`, the API around the core, the Rattle build proves memory safety
only. It could panic or give a wrong answer. Builds by cargo are not covered: that the twin does the same is tested.

## What was tested

- The URL tests of [web-platform-tests](https://github.com/web-platform-tests/wpt) at commit `cd125d3e`, in `oracle/wpt/`:

  | File | rattle_url | url 2.5.9 | of |
  |---|---:|---:|---:|
  | urltestdata.json | 987 | 928 | 987 |
  | urltestdata-javascript-only.json | 3 | 3 | 3 |
  | setters_tests.json | 284 | 263 | 284 |
  | IdnaTestV2.json | 2,675 | 1,918 | 2,675 |
  | IdnaTestV2-removed.json | 20 | 20 | 20 |
  | toascii.json | 261 | 240 | 261 |
  | percent-encoding.json, its UTF-8 part | 8 | 8 | 8 |
  | All | 4,238 | 3,380 | 4,238 |

  Most of what url fails is one change of 2026: a host name that is ASCII is now taken as it is, even if it has punycode
  that stands for nothing, such as `xn--a`.
- 4 tests in `oracle/` against url 2.5.9 and, where the two differ, [ada](https://github.com/ada-url/ada) by its crate
  ada-url 4.0.0, a separate implementation of the Standard. With 4 seeds: 10,000,000 generated URLs, 5,000,000 joins,
  5,000,000 changes and about 7,800,000 host names, and every character as a name. Wherever url differed, ada gave this
  library's result, but for 118 changes to paths after `/.`, which ada can't be asked about. URLs left by the two setters
  named under [Limits](#limits) weren't compared further. Run them with
  `cd oracle && cargo test --release`.
- The feature serde, in `oracle/tests/with_serde.rs`, against url 2.5.9 with its feature serde: 250,031 texts and 308 other JSON
  values, in JSON and bincode. Both wrote the same, and refused the same with the same words. 2,814 texts are not in that
  comparison, since the two parsers differ on them.
- Unix file paths, in `oracle/paths/`, against url 2.5.9: 4 seeds of 1,000,000 generated paths and 1,000,000 generated URLs, with
  the same results.
- **Windows file paths: the same tests, but in an interpreter.** We have no Windows machine.
  [Miri](https://github.com/rust-lang/miri) on x86-64 Linux ran this library, the Windows code of the real url 2.5.9 and that
  of Rust's own `Path`, all compiled for `x86_64-pc-windows-gnu`. The results were the same for 3,192 listed and 4,500
  generated paths, each as a file and as a directory, for 884 listed and 12,000 generated URLs, for 5 paths that aren't
  Unicode, and for the examples in url's own Windows tests. The generated paths were stopped there by a time limit, and
  Miri's checks of memory were off in these long runs. In 4
  comparisons only url refused a server name, for its punycode, as under [Limits](#limits). Of 838 URLs the paths weren't
  compared, since the two parsers differ on them. 6 mistakes that we planted in the Windows code were all found.
  `cargo check` passes for `x86_64-pc-windows-gnu` and `x86_64-pc-windows-msvc`, with serde.
  **Not run:** anything on a real Windows or in Wine, a linked Windows program, and a Rattle build for Windows.
- 14 unit tests, under rustc (`cargo test`), under Rattle (`bazel test //:rattle_url_test`) and, for Windows, in Miri.
- `cd oracle && cargo run -q --bin twin -- --check` says whether `core/twin/` is up to date. The programs in `bench/` print
  the same checksums over the proved core, over its twin and over url 2.5.9.

## Speed

[bench/RESULTS.md](bench/RESULTS.md) has the numbers, the commands and the rivals, also where this library is slower.

## Limits

- Where url 2.5.9 and the Standard differ, this follows the Standard. So it takes invalid punycode in ASCII names, and it
  keeps empty segments in paths of `file:` URLs. `set_host(Some(""))` is an error if the URL has a user or a port.
- As in url, `set_path` on a URL such as `mailto:` doesn't escape `?` and `#`, and `set_host` leaves `localhost` in a `file:`
  URL, so those two can leave a URL that reads differently when it is parsed again.
- A label of more than 1,000 characters that aren't all ASCII is refused, as in url.
- `ParseOptions` has no `syntax_violation_callback`. `socket_addrs` is left out.
- A Windows path has to be Unicode and to start with a drive or with a server and share, as in url. On a system that is
  neither Unix nor Windows the library doesn't compile.
- url's `serialize_internal` and `deserialize_internal`, which write its offsets, are left out.
- Rattle has no `&url[Position::A..Position::B]`. `url.between(Position::A, Position::B)` does the same there.
- All the results above are from x86-64 Linux, and those for Windows from Miri there. No other platform is claimed to work.

## Credits

The structure and some code are from the crates of rust-url by the rust-url developers, used under the MIT License. The
tables come from Unicode data by way of ICU4X, under the Unicode License v3. The tests in `oracle/wpt/` are by the
web-platform-tests contributors, under the 3-Clause BSD License. The notices are in `NOTICE`. What was added is under the
MIT License in `LICENSE`.
