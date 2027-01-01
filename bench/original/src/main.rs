//! The same workloads over url 2.5.9 and percent-encoding 2.3.2.

#[path = "../../src/work.rs"]
mod work;

use percent_encoding::{AsciiSet, CONTROLS, percent_decode_str, utf8_percent_encode};

const PATH: &AsciiSet = &CONTROLS
    .add(b' ')
    .add(b'"')
    .add(b'#')
    .add(b'<')
    .add(b'>')
    .add(b'?')
    .add(b'^')
    .add(b'`')
    .add(b'{')
    .add(b'}');

fn encode_path(text: &str) -> String {
    utf8_percent_encode(text, PATH).collect()
}

fn decode(text: &str) -> Vec<u8> {
    percent_decode_str(text).collect()
}

fn main() {
    work::run(&work::Names { encode_path, decode });
}
