//! The workloads over rattle_url, for cargo and for Rattle.

mod work;

use rattle_url::percent::{Set, decode, encode_into};

fn encode_path(text: &str) -> String {
    let mut out = String::new();
    encode_into(&mut out, text, Set::Path);
    out
}

fn decode_text(text: &str) -> Vec<u8> {
    decode(text.as_bytes())
}

fn main() {
    work::run(&work::Names { encode_path, decode: decode_text });
}
