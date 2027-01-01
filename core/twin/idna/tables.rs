//! Looking things up in Unicode's tables. The code is safe and ends whatever they hold.

mod data;

/// What the mapping table does with a character.
pub const KEPT: u32 = 0;
pub const REFUSED: u32 = 1;
pub const IGNORED: u32 = 2;
/// It becomes another one. Those after it in its range become the ones after that.
pub const SHIFTED: u32 = 3;
pub const TEXT: u32 = 4;

// Joining types.
pub const LEFT: u8 = 1;
pub const RIGHT: u8 = 2;
pub const DUAL: u8 = 3;
pub const TRANSPARENT: u8 = 4;

// Bidi classes. All others are 0.
pub const L: u8 = 1;
pub const R: u8 = 2;
pub const AL: u8 = 3;
pub const AN: u8 = 4;
pub const EN: u8 = 5;
pub const ES: u8 = 6;
pub const CS: u8 = 7;
pub const ET: u8 = 8;
pub const ON: u8 = 9;
pub const BN: u8 = 10;
pub const NSM: u8 = 11;

/// How many of the sorted `keys` are at most `key`.
fn count_to(keys: &[u32], key: u32) -> usize
{
    count_between(keys, key, 0, keys.len())
}

/// The same, if the answer is from `low` to `high`.
fn count_between(keys: &[u32], key: u32, low: usize, high: usize) -> usize
{
    let mut low = low;
    let mut high = high;
    while low < high {
        let middle = low + (high - low) / 2;
        if keys[middle] <= key {
            low = middle + 1;
        } else {
            high = middle;
        }
    }
    if low <= keys.len() { low } else { 0 }
}

/// The value of the range that `key` is in, and where that starts. `blocks` counts the ranges that start
/// before each block of 256 characters.
fn range_value(starts: &[u32], values: &[u32], blocks: &[u16], key: u32) -> (u32, u32) {
    let block = (key / 256) as usize;
    if block + 1 >= blocks.len() {
        return (REFUSED, 0);
    }
    let high = blocks[block + 1] as usize;
    if high > starts.len() {
        return (REFUSED, 0);
    }
    let count = count_between(starts, key, blocks[block] as usize, high);
    if count == 0 || count > values.len() {
        return (REFUSED, 0);
    }
    (values[count - 1], starts[count - 1])
}

/// The kind of `c`'s mapping, its value, and the start of its range.
pub fn mapping(c: u32) -> (u32, u32, u32) {
    let (value, start) = range_value(&data::MAP_STARTS, &data::MAP_VALUES, &data::MAP_BLOCKS, c);
    (value % 8, value / 8, start)
}

pub fn mapped() -> &'static [u32] {
    &data::MAP_TEXT
}

/// Part of `pool`: `place` is its start times 32, plus its length.
pub fn text(pool: &[u32], place: u32) -> &[u32] {
    let start = (place / 32) as usize;
    let len = (place % 32) as usize;
    if start > pool.len() || len > pool.len() - start {
        return &[];
    }
    &pool[start..start + len]
}

/// The full canonical decomposition of `c`, or nothing if it has none.
pub fn decomposition(c: u32) -> &'static [u32] {
    let count = count_to(&data::SPLIT_KEYS, c);
    if count == 0 || count > data::SPLIT_PLACES.len() {
        return &[];
    }
    if data::SPLIT_KEYS[count - 1] != c {
        return &[];
    }
    text(&data::SPLIT_TEXT, data::SPLIT_PLACES[count - 1])
}

/// The character that `a` and `b` compose to. The table is sorted by `b` and then `a`.
pub fn composition(a: u32, b: u32) -> Option<u32> {
    let group = count_to(&data::JOIN_SECONDS, b);
    if group == 0 || group >= data::JOIN_GROUPS.len() {
        return None;
    }
    if data::JOIN_SECONDS[group - 1] != b {
        return None;
    }
    let start = data::JOIN_GROUPS[group - 1] as usize;
    let end = data::JOIN_GROUPS[group] as usize;
    if start > end || end > data::JOIN_FIRSTS.len() || end > data::JOIN_RESULTS.len() {
        return None;
    }
    let firsts = &data::JOIN_FIRSTS[start..end];
    let count = count_to(firsts, a);
    if count == 0 {
        return None;
    }
    if firsts[count - 1] == a { Some(data::JOIN_RESULTS[start + count - 1]) } else { None }
}

/// The packed properties of `c`, which the functions below take apart.
pub fn properties(c: u32) -> u32 {
    let (value, _) = range_value(&data::PROPERTY_STARTS, &data::PROPERTY_VALUES, &data::PROPERTY_BLOCKS, c);
    value
}

pub fn bidi(properties: u32) -> u8 {
    (properties % 16) as u8
}

pub fn joining(properties: u32) -> u8 {
    (properties / 16 % 8) as u8
}

pub fn is_mark(properties: u32) -> bool {
    properties / 128 % 2 == 1
}

/// Whether a text of only such characters is in normal form C: none of them joins one before it.
pub fn is_inert(properties: u32) -> bool {
    properties / 65536 == 1
}

/// The canonical combining class.
pub fn class(properties: u32) -> u8 {
    (properties / 256 % 256) as u8
}
