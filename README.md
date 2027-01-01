<h1 align="center">rattle_url</h1>

<p align="center">
  <em>One string, and where each of its parts starts and ends.</em>
</p>

<p align="center">
  <img src="https://img.shields.io/badge/license-MIT%20AND%20Unicode--3.0-111111?style=flat-square" alt="License: MIT AND Unicode-3.0">
  <img src="https://img.shields.io/badge/dependencies-none-111111?style=flat-square" alt="Dependencies: none">
  <img src="https://img.shields.io/badge/Rattle%20build-memory%20safety%20proved-111111?style=flat-square" alt="Rattle build: memory safety proved">
</p>

`https:/Example.COM:443/a/../b` looks broken. By the WHATWG rules it still reads as `https://example.com/b`.

`rattle_url` reads and changes URLs by the WHATWG rules, for [Rattle](https://github.com/anthropics/rattle) and Rust, with no dependencies: a port of
[url](https://github.com/servo/rust-url) 2.5.9 under the same names, with what it needs of idna, percent-encoding and
form_urlencoded.

## Features

- **The names of url.** `Url::parse`, `join`, `query_pairs`, `path_segments_mut`, `set_host`, `origin` and the rest are
  called what they are called there.
- **Changes are escaped.** `query_pairs_mut` and the setters for the user, path, query and fragment escape what they write.
- **International host names.** `münchen.de` becomes `xn--mnchen-3ya.de`. [Limits](#limits) says which names are refused.
- **Compared with the original.** Parsing, joining, changing and host names are tested against url 2.5.9.
- **Memory safety is proved** in the Rattle build. [Proof status](#proof-status) says what that covers and what it doesn't.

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

```rust
use rattle_url::Url;

let base = Url::parse("https://example.com/a/b?page=1").unwrap();
let mut url = base.join("../c d").unwrap();
url.query_pairs_mut().append_pair("q", "x&y");
assert_eq!(url.as_str(), "https://example.com/c%20d?q=x%26y");
```

## How it works

A `Url` is the text itself and the places where its parts start and end. Reading a part is taking a slice.

```mermaid
%%{init: {"flowchart": {"defaultRenderer": "elk"}} }%%
flowchart TD
    text[/"Url::parse(text)"/] --> parser["Parser::parse_url"]
    rel[/"base.join(text)"/] -->|"with the base's parts"| parser
    parser --> special{"http, https, ws, wss, ftp or file?"}
    special -->|"yes"| host["Host::parse"]
    special -->|"no"| opaque["Host::parse_opaque"]
    host -->|"names"| idna["idna::to_ascii, with src/tables.rs"]
    host -->|"in brackets"| v6["an IPv6 address"]
    idna -->|"ends in a number"| v4["an IPv4 address"]
    idna --> url(["Url: one String and its offsets"])
    v4 --> url
    v6 --> url
    opaque --> url
    special -.->|"no host, as in mailto:"| url
    class text,rel source
    class parser,host,opaque,idna,v4,v6 step
    class special choice
    class url output
    classDef source fill:#2a4858,stroke:#00f0ff,color:#e0e0e0
    classDef step fill:#1a1a2a,stroke:#8888cc,color:#c0c0c0
    classDef choice fill:#3a3a1a,stroke:#ffcc00,color:#e0e0e0
    classDef output fill:#1a3a2a,stroke:#00ff88,color:#e0e0e0
```

## What was tested

- 8 unit tests, which pass under rustc (`cargo test`) and under Rattle (`bazel test //:rattle_url_test`).
- 4 tests in `oracle/` against url 2.5.9, all passing: generated URLs, joins, changes and host names have to give the
  same parts or the same error. Names that only `rattle_url` refuses (see [Limits](#limits)) are counted apart, and tabs
  and newlines in `file:` URLs, where the two differ, are taken out first. A few other inputs, which the tests name, are
  left out. Run them with `cd oracle && cargo test --release`.
- The table in `src/tables.rs` is generated, and generating it again gives the same file:
  `cd oracle && cargo run -q --bin gen_idna`.
- `bench/` prints the same 3 checksums when rustc and when Rattle compiled it. No speed is claimed here.

## Proof status

The Rattle build of this crate and of its tests is proved (`bazel build //:rattle_url` checks it), with Rattle at commit
`3237c149`. For `.rs` files such a proof means memory safety, no undefined behaviour, and nothing more. There are no
contracts here, so nothing is proved about what the functions return, and the code can still panic, run forever or give
wrong answers. Builds by cargo are not covered. The rule sets `const_eval`, which the proof
needs for a static.

## Limits

- Host names with a combining mark, a joiner or a right-to-left letter are refused with `IdnaError`, and so are `xn--`
  labels that stand for one. url accepts them if they are valid. Some rare characters are refused too: see `is_rare` in
  `oracle/src/bin/gen_idna.rs`. Variation selectors are dropped, not refused. All this is for
  `http`, `https`, `ws`, `wss`, `ftp` and `file` URLs; in others, a host name is only escaped.
- url's optional features, file paths (`from_file_path`, `to_file_path`), `Position`, `ParseOptions` and
  `make_relative` are left out.
- All the results above are from x86-64 Linux. No other platform is claimed to work.

## Credits

This is a port of the crates of rust-url by the rust-url developers, used under the MIT License. The table of host name
characters comes from Unicode data by way of idna, under the Unicode License v3. Both notices are in `NOTICE`. What was
added is under the MIT License in `LICENSE`.
