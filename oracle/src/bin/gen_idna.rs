//! Writes core/src/idna/tables/data.rt to stdout, from the Unicode data in ICU4X, which url uses too.
//!   cd oracle; cargo run -q --bin gen_idna > ../core/src/idna/tables/data.rt

use std::collections::{BTreeMap, BTreeSet};

use icu_normalizer::{ComposingNormalizerBorrowed, DecomposingNormalizerBorrowed};
use icu_normalizer::properties::{
    CanonicalCombiningClassMapBorrowed, CanonicalCompositionBorrowed, CanonicalDecompositionBorrowed, Decomposed,
};
use icu_normalizer::uts46::Uts46MapperBorrowed;
use icu_properties::CodePointMapData;
use icu_properties::props::{BidiClass, GeneralCategory, GeneralCategoryGroup, JoiningType};

// As in core/src/idna/tables.rt.
const KEPT: u32 = 0;
const REFUSED: u32 = 1;
const IGNORED: u32 = 2;
const SHIFTED: u32 = 3;
const TEXT: u32 = 4;

fn print(name: &str, about: &str, items: &[u32]) {
    print_as("u32", name, about, items);
}

/// How many of the ranges start before each block of 256 characters, up to the last one's end.
fn blocks(starts: &[u32]) -> Vec<u32> {
    (0..=0x1100u32).map(|block| starts.partition_point(|start| *start < block * 256) as u32).collect()
}

fn print_as(kind: &str, name: &str, about: &str, items: &[u32]) {
    println!("/// {about}");
    println!("pub static {name}: [{kind}; {}] = [", items.len());
    let mut line = String::from("   ");
    for item in items {
        let next = format!(" {item},");
        if line.len() + next.len() > 110 {
            println!("{line}");
            line = String::from("   ");
        }
        line.push_str(&next);
    }
    println!("{line}");
    println!("];");
    println!();
}

/// Appends `text` to the pool if it isn't there, and gives its place.
fn place(pool: &mut Vec<u32>, text: &[u32]) -> u32 {
    assert!(text.len() < 32);
    let start = pool.windows(text.len()).position(|w| w == text).unwrap_or_else(|| {
        pool.extend_from_slice(text);
        pool.len() - text.len()
    });
    start as u32 * 32 + text.len() as u32
}

fn bidi(class: BidiClass) -> u32 {
    let known = [
        BidiClass::LeftToRight,
        BidiClass::RightToLeft,
        BidiClass::ArabicLetter,
        BidiClass::ArabicNumber,
        BidiClass::EuropeanNumber,
        BidiClass::EuropeanSeparator,
        BidiClass::CommonSeparator,
        BidiClass::EuropeanTerminator,
        BidiClass::OtherNeutral,
        BidiClass::BoundaryNeutral,
        BidiClass::NonspacingMark,
    ];
    known.iter().position(|k| *k == class).map_or(0, |i| i as u32 + 1)
}

fn joining(kind: JoiningType) -> u32 {
    match kind {
        JoiningType::LeftJoining => 1,
        JoiningType::RightJoining => 2,
        JoiningType::DualJoining => 3,
        JoiningType::Transparent => 4,
        _ => 0,
    }
}

fn main() {
    let mapper = Uts46MapperBorrowed::new();
    let quick = ComposingNormalizerBorrowed::new_nfc();
    let nfd = DecomposingNormalizerBorrowed::new_nfd();
    let split = CanonicalDecompositionBorrowed::new();
    let join = CanonicalCompositionBorrowed::new();
    let classes = CanonicalCombiningClassMapBorrowed::new();
    let bidi_classes = CodePointMapData::<BidiClass>::new();
    let joining_types = CodePointMapData::<JoiningType>::new();
    let categories = CodePointMapData::<GeneralCategory>::new();

    let (mut map_starts, mut map_values, mut map_text) = (Vec::new(), Vec::new(), Vec::new());
    let (mut property_starts, mut property_values) = (Vec::new(), Vec::new());
    let (mut split_keys, mut split_places, mut split_text) = (Vec::new(), Vec::new(), Vec::new());
    let mut joins: BTreeMap<u32, BTreeMap<u32, u32>> = BTreeMap::new();

    let seconds: BTreeSet<u32> = ('\0'..=char::MAX)
        .filter_map(|c| match split.decompose(c) {
            Decomposed::Expansion(_, b) => Some(b.into()),
            _ => None,
        })
        .collect();

    for code in 0..0x11_0000u32 {
        let value = match char::from_u32(code) {
            None => REFUSED,
            Some(c) => {
                let to: Vec<u32> = mapper.map_normalize(std::iter::once(c)).map(u32::from).collect();
                match to[..] {
                    [] => IGNORED,
                    _ if to.contains(&0xfffd) => REFUSED,
                    [only] if only == code => KEPT,
                    [only] => only * 8 + SHIFTED,
                    _ => place(&mut map_text, &to) * 8 + TEXT,
                }
            }
        };
        let goes_on = match map_values.last() {
            Some(last) if last % 8 == SHIFTED => {
                value % 8 == SHIFTED && value / 8 == last / 8 + (code - map_starts.last().unwrap())
            }
            Some(last) => *last == value && value % 8 != TEXT,
            None => false,
        };
        if !goes_on {
            map_starts.push(code);
            map_values.push(value);
        }

        let mark = GeneralCategoryGroup::Mark.contains(categories.get32(code)) as u32;
        let class = char::from_u32(code).map_or(0, |c| u32::from(classes.get_u8(c)));
        // A starter that normal form C allows and that is the second half of no pair.
        let inert = char::from_u32(code).is_some_and(|c| class == 0 && quick.is_normalized(c.encode_utf8(&mut [0; 4])))
            && !seconds.contains(&code)
            && !(0x1161..0x1200).contains(&code);
        let inert = u32::from(inert);
        // core/src/idna/bidi.rt looks only there for these.
        let is_right = char::from_u32(code).is_some() && matches!(bidi(bidi_classes.get32(code)), 2..=4);
        let blocks = [0x590..0x900, 0xfb00..0xff00, 0x10800..0x11000, 0x1e800..0x1f000];
        let is_kept = char::from_u32(code)
            .is_some_and(|c| mapper.map_normalize(std::iter::once(c)).eq(std::iter::once(c)));
        assert!(!is_right || !is_kept || blocks.iter().any(|b| b.contains(&code)), "U+{code:04X}");
        let value = bidi(bidi_classes.get32(code)) + 16 * joining(joining_types.get32(code)) + 128 * mark + 256 * class + 65536 * inert;
        if property_values.last() != Some(&value) {
            property_starts.push(code);
            property_values.push(value);
        }

        let Some(c) = char::from_u32(code) else {
            continue;
        };
        if (0xac00..0xd7a4).contains(&code) {
            continue;
        }
        let parts = nfd.normalize(c.encode_utf8(&mut [0; 4])).chars().map(u32::from).collect::<Vec<_>>();
        if parts != [code] {
            split_keys.push(code);
            split_places.push(place(&mut split_text, &parts));
        }
        if let Decomposed::Expansion(a, b) = split.decompose(c)
            && join.compose(a, b) == Some(c)
        {
            joins.entry(b.into()).or_default().insert(a.into(), code);
        }
    }

    println!("//! Unicode's data, written by oracle/src/bin/gen_idna.rs from ICU4X. Do not edit.");
    println!();
    print("MAP_STARTS", "Where each range of the mapping table starts.", &map_starts);
    print("MAP_VALUES", "What becomes of a range: a kind, plus 8 times a character or a place in MAP_TEXT.", &map_values);
    print_as("u16", "MAP_BLOCKS", "How many ranges start before each 256 characters.", &blocks(&map_starts));
    print("MAP_TEXT", "What characters that become several become.", &map_text);
    print("PROPERTY_STARTS", "Where each range of equal properties starts.", &property_starts);
    print("PROPERTY_VALUES", "Bidi class, joining type, whether it is a mark, combining class, and whether it is inert.", &property_values);
    print_as("u16", "PROPERTY_BLOCKS", "How many ranges start before each 256 characters.", &blocks(&property_starts));
    print("SPLIT_KEYS", "The characters that have a canonical decomposition.", &split_keys);
    print("SPLIT_PLACES", "Where theirs are in SPLIT_TEXT.", &split_places);
    print("SPLIT_TEXT", "Canonical decompositions.", &split_text);
    let seconds: Vec<u32> = joins.keys().copied().collect();
    let mut groups = vec![0];
    let (mut firsts, mut results) = (Vec::new(), Vec::new());
    for group in joins.values() {
        firsts.extend(group.keys());
        results.extend(group.values());
        groups.push(firsts.len() as u32);
    }
    print("JOIN_SECONDS", "The second halves of the pairs that compose.", &seconds);
    print("JOIN_GROUPS", "Where the pairs of each second half start, and the end.", &groups);
    print("JOIN_FIRSTS", "The first halves, sorted within each group.", &firsts);
    print("JOIN_RESULTS", "What the pairs compose to.", &results);
    eprintln!(
        "{} mapped ranges, {} property ranges, {} decompositions, {} compositions",
        map_starts.len(),
        property_starts.len(),
        split_keys.len(),
        firsts.len()
    );
}
