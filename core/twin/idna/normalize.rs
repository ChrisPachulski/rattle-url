//! Unicode's normal form C.

use super::tables;

const L_BASE: u32 = 0x1100;
const V_BASE: u32 = 0x1161;
const T_BASE: u32 = 0x11a7;
const S_BASE: u32 = 0xac00;

/// Normal form C.
pub fn to_nfc(input: &[u32]) -> Vec<u32> {
    if is_simple(input) {
        return input.to_vec();
    }
    let mut out = Vec::with_capacity(input.len());
    for &c in input {
        decompose(&mut out, c);
    }
    let sorted = sort_marks(&out);
    compose(&sorted)
}

/// Whether `input` is in that form already.
pub fn is_nfc(input: &[u32]) -> bool {
    let normal = to_nfc(input);
    if normal.len() != input.len() {
        return false;
    }
    let mut i = 0;
    while i < input.len() && i < normal.len() {
        if input[i] != normal[i] {
            return false;
        }
        i += 1;
    }
    true
}

/// Whether no character of `input` can change or join another. Those below U+0300 never do.
fn is_simple(input: &[u32]) -> bool {
    for &c in input {
        if c >= 0x300 && !tables::is_inert(tables::properties(c)) {
            return false;
        }
    }
    true
}

fn decompose(out: &mut Vec<u32>, c: u32) {
    if c < 0xc0 {
        out.push(c);
        return;
    }
    if c >= S_BASE && c < S_BASE + 11172 {
        let s = c - S_BASE;
        out.push(L_BASE + s / 588);
        out.push(V_BASE + s % 588 / 28);
        if s % 28 != 0 {
            out.push(T_BASE + s % 28);
        }
        return;
    }
    let text = tables::decomposition(c);
    if text.len() == 0 {
        out.push(c);
    } else {
        out.extend_from_slice(text);
    }
}

fn class_of(c: u32) -> u8 {
    if c < 0x300 { 0 } else { tables::class(tables::properties(c)) }
}

/// Puts each run of marks in the order of their classes, and keeps the order within a class.
fn sort_marks(input: &[u32]) -> Vec<u32> {
    let mut out: Vec<u32> = Vec::with_capacity(input.len());
    let mut run: Vec<(u8, u32)> = Vec::new();
    for &c in input {
        let class = class_of(c);
        if class == 0 {
            flush(&mut out, &mut run);
            out.push(c);
        } else {
            run.push((class, c));
        }
    }
    flush(&mut out, &mut run);
    out
}

/// Appends the run by class, and empties it. This takes one pass for each class that it has.
fn flush(out: &mut Vec<u32>, run: &mut Vec<(u8, u32)>) {
    if run.len() == 0 {
        return;
    }
    let mut class: u8 = 0;
    while class < 255 {
        // The next class that the run has.
        let mut next: u8 = 255;
        for &(k, _) in &*run {
            if k > class && k < next {
                next = k;
            }
        }
        for &(k, c) in &*run {
            if k == next {
                out.push(c);
            }
        }
        if next <= class {
            break;
        }
        class = next;
    }
    run.clear();
}

fn join(a: u32, b: u32) -> Option<u32> {
    if a >= L_BASE && a < L_BASE + 19 && b >= V_BASE && b < V_BASE + 21 {
        return Some(S_BASE + ((a - L_BASE) * 21 + (b - V_BASE)) * 28);
    }
    if a >= S_BASE && a < S_BASE + 11172 && (a - S_BASE) % 28 == 0 && b > T_BASE && b < T_BASE + 28 {
        return Some(a + (b - T_BASE));
    }
    tables::composition(a, b)
}

/// Joins each starter with the marks after it that nothing blocks.
fn compose(input: &[u32]) -> Vec<u32> {
    let mut out: Vec<u32> = Vec::with_capacity(input.len());
    // Where the last starter stands in `out`, if there is one.
    let mut starter = 0;
    let mut has_starter = false;
    // The class of what was last kept after it.
    let mut last: u8 = 0;
    for &c in input {
        let class = class_of(c);
        if has_starter && starter < out.len() {
            let is_next = out.len() - starter == 1;
            if is_next || (last != 0 && last < class) {
                if let Some(joined) = join(out[starter], c) {
                    out[starter] = joined;
                    continue;
                }
            }
        }
        if class == 0 {
            starter = out.len();
            has_starter = true;
        }
        last = class;
        out.push(c);
    }
    out
}
