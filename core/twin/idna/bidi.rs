//! The Bidi rule, RFC 5893 section 2.

use super::tables;

/// Whether a name follows the rule, which binds all its labels if one has a right-to-left letter.
pub fn is_valid(name: &[u32]) -> bool {
    if !has_right_to_left(name) {
        return true;
    }
    let mut start = 0;
    while start <= name.len() {
        let end = super::next_dot(name, start);
        if !is_valid_label(&name[start..end]) {
            return false;
        }
        start = end + 1;
    }
    true
}

fn class_of(c: u32) -> u8 {
    tables::bidi(tables::properties(c))
}

fn has_right_to_left(name: &[u32]) -> bool {
    for &c in name {
        // All right-to-left letters and Arabic numbers are in these blocks, as gen_idna.rs checks.
        if (c >= 0x590 && c < 0x900)
            || (c >= 0xfb00 && c < 0xff00)
            || (c >= 0x10800 && c < 0x11000)
            || (c >= 0x1e800 && c < 0x1f000)
        {
            let class = class_of(c);
            if class == tables::R || class == tables::AL || class == tables::AN {
                return true;
            }
        }
    }
    false
}

fn is_valid_label(label: &[u32]) -> bool {
    if label.len() == 0 {
        return true;
    }
    let first = class_of(label[0]);
    let is_right = first == tables::R || first == tables::AL;
    if !is_right && first != tables::L {
        return false;
    }
    let mut has_european = false;
    let mut has_arabic = false;
    // The class of the last character that isn't a nonspacing mark.
    let mut last = first;
    for &c in label {
        let class = class_of(c);
        let is_allowed = class == tables::EN
            || class == tables::ES
            || class == tables::CS
            || class == tables::ET
            || class == tables::ON
            || class == tables::BN
            || class == tables::NSM
            || if is_right {
                class == tables::R || class == tables::AL || class == tables::AN
            } else {
                class == tables::L
            };
        if !is_allowed {
            return false;
        }
        if class == tables::EN {
            has_european = true;
        }
        if class == tables::AN {
            has_arabic = true;
        }
        if class != tables::NSM {
            last = class;
        }
    }
    if is_right {
        !(has_european && has_arabic)
            && (last == tables::R || last == tables::AL || last == tables::EN || last == tables::AN)
    } else {
        last == tables::L || last == tables::EN
    }
}
