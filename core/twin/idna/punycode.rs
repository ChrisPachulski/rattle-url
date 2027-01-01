//! Punycode, RFC 3492.

const MAX: u64 = 4294967295;

/// `t` of the digit at `k`.
fn threshold(k: u64, bias: u64) -> u64
{
    if k <= bias {
        1
    } else if k - bias >= 26 {
        26
    } else {
        k - bias
    }
}

/// The bias after a delta. `count` is how many letters there are now.
fn adapt(delta: u64, count: u64, is_first: bool) -> u64
{
    let mut delta = if is_first { delta / 700 } else { delta / 2 };
    delta = delta.saturating_add(delta / count);
    let mut k: u64 = 0;
    while delta > 455 && k < 1000 {
        delta /= 35;
        k += 36;
    }
    k + 36 * (delta % 456) / (delta % 456 + 38)
}

fn value_of(c: u32) -> Option<u64>
{
    if c >= 97 && c <= 122 {
        Some((c - 97) as u64)
    } else if c >= 65 && c <= 90 {
        Some((c - 65) as u64)
    } else if c >= 48 && c <= 57 {
        Some((c - 22) as u64)
    } else {
        None
    }
}

/// The last hyphen, if any.
fn last_hyphen(input: &[u32]) -> Option<usize>
{
    let mut i = input.len();
    while i > 0 {
        i -= 1;
        if input[i] == 45 {
            return Some(i);
        }
    }
    None
}

/// What follows `xn--`, decoded. `None` if it isn't punycode.
pub fn decode(input: &[u32]) -> Option<Vec<u32>> {
    let mut out = Vec::with_capacity(input.len());
    let mut at = 0;
    // A hyphen that nothing precedes is no delimiter, and no digit either.
    if let Some(hyphen) = last_hyphen(input)
        && hyphen > 0
    {
        for &c in &input[..hyphen] {
            if c >= 128 {
                return None;
            }
            out.push(c);
        }
        at = hyphen + 1;
    }
    let mut n: u64 = 128;
    let mut i: u64 = 0;
    let mut bias: u64 = 72;
    let mut is_first = true;
    while at < input.len() {
        let old = i;
        let mut weight: u64 = 1;
        let mut k: u64 = 36;
        loop {
            if at >= input.len() {
                return None;
            }
            let digit = value_of(input[at])?;
            at += 1;
            i += digit * weight;
            if i > MAX {
                return None;
            }
            let t = threshold(k, bias);
            if digit < t {
                break;
            }
            weight *= 36 - t;
            if weight > MAX {
                return None;
            }
            if k < 8589934592 {
                k += 36;
            }
        }
        let count = out.len() as u64 + 1;
        bias = adapt(i - old, count, is_first);
        is_first = false;
        n += i / count;
        i %= count;
        if n > 0x10ffff || (n >= 0xd800 && n < 0xe000) {
            return None;
        }
        out.insert(i as usize, n as u32);
        i += 1;
    }
    Some(out)
}

fn letter(value: u64) -> u8
{
    if value < 26 { 97 + value as u8 } else { 22 + value as u8 }
}

/// The smallest character that is at least `low`, or `MAX`.
fn smallest(label: &[u32], low: u64) -> u64
{
    let mut best = MAX;
    for &c in label {
        if c as u64 >= low && (c as u64) < best {
            best = c as u64;
        }
    }
    best
}

/// Appends one delta as digits.
fn write_delta(out: &mut Vec<u8>, delta: u64, bias: u64)
{
    let mut q = delta;
    // Past this many steps the threshold no longer changes.
    let mut k: u64 = 36;
    loop {
        let t = threshold(k, bias);
        if q < t {
            break;
        }
        out.push(letter(t + (q - t) % (36 - t)));
        q = (q - t) / (36 - t);
        if k < 8589934592 {
            k += 36;
        }
    }
    out.push(letter(q));
}

/// Appends `label` in punycode, without `xn--`.
pub fn encode(out: &mut Vec<u8>, label: &[u32])
{
    let mut done: u64 = 0;
    for &c in label {
        if c < 128 {
            out.push(c as u8);
            done += 1;
        }
    }
    if done > 0 {
        out.push(45);
    }
    let basic = done;
    let mut n: u64 = 128;
    let mut delta: u64 = 0;
    let mut bias: u64 = 72;
    while n < MAX {
        let next = smallest(label, n);
        if next == MAX {
            break;
        }
        delta = delta.saturating_add((next - n).saturating_mul(done + 1));
        n = next;
        for &c in label {
            if (c as u64) < n {
                delta = delta.saturating_add(1);
            }
            if c as u64 == n {
                write_delta(out, delta, bias);
                bias = adapt(delta, done + 1, done == basic);
                delta = 0;
                done = done.saturating_add(1) % 4294967296;
            }
        }
        delta = delta.saturating_add(1);
        n += 1;
    }
}
