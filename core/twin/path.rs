//! Writing a URL's path.


use crate::percent::encode;
use crate::sets::{Set, table};
use crate::text::{Kind, at, is_drive, is_file, is_letter, is_slash, append, part};

/// `%2e`, of either case, at `i`.
fn is_escaped_dot(segment: &[u8], i: usize) -> bool
{
    at(segment, i) == b'%' && at(segment, i.saturating_add(1)) == b'2' && {
        let last = at(segment, i.saturating_add(2));
        last == b'e' || last == b'E'
    }
}

/// How many dots `segment` is, up to two. 0 if it is anything else.
pub fn dots(segment: &[u8]) -> u8 {
    let len = segment.len();
    if len == 0 || len > 6 {
        return 0;
    }
    let mut i = 0;
    let mut count: u8 = 0;
    while i < len {
        if segment[i] == b'.' {
            i += 1;
        } else if is_escaped_dot(segment, i) {
            i += 3;
        } else {
            return 0;
        }
        count = count.saturating_add(1);
    }
    if count > 2 { 0 } else { count }
}

/// Removes the path's last segment, but not a drive letter that is all of a file's path.
pub fn shorten(out: &mut Vec<u8>, path_start: usize, kind: Kind)
{
    let len = out.len();
    if is_file(kind) && len - path_start == 3 && is_letter(out[path_start + 1]) && out[path_start + 2] == b':' {
        return;
    }
    let mut end = len;
    while end > path_start {
        end -= 1;
        if out[end] == b'/' {
            break;
        }
    }
    out.truncate(end);
}

/// Where the segment from `start` ends. With `stops`, a query or a fragment ends it too.
fn segment_end(input: &[u8], start: usize, kind: Kind, stops: bool) -> usize
{
    let mut i = start;
    while i < input.len() {
        let x = input[i];
        if is_slash(x, kind) || (stops && (x == b'?' || x == b'#')) {
            return i;
        }
        i += 1;
    }
    i
}

/// Writes the segments of `input`, each after a slash, and resolves the dotted ones. Gives where the
/// path ends.
pub fn parse_path(out: &mut Vec<u8>, path_start: usize, kind: Kind, input: &[u8], stops: bool) -> usize
{
    let mut start = 0;
    while start <= input.len() {
        let end = segment_end(input, start, kind, stops);
        let has_more = end < input.len() && is_slash(input[end], kind);
        let segment = &input[start..end];
        let dots = dots(segment);
        if dots == 2 {
            shorten(out, path_start, kind);
        }
        if dots > 0 {
            if !has_more {
                out.push(b'/');
            }
        } else {
            out.push(b'/');
            if is_file(kind) && out.len() == path_start + 1 && is_drive(segment) {
                encode(out, &segment[..1], table(Set::Path));
                out.push(b':');
            } else {
                encode(out, segment, table(Set::Path));
            }
        }
        if !has_more {
            return end;
        }
        start = end + 1;
    }
    input.len()
}

/// The path after an authority.
pub fn parse_path_start(out: &mut Vec<u8>, kind: Kind, input: &[u8], stops: bool) -> usize
{
    let path_start = out.len();
    if input.len() > 0 && is_slash(input[0], kind) {
        return 1 + parse_path(out, path_start, kind, &input[1..], stops);
    }
    match kind {
        // The path of any other URL may be empty.
        Kind::Other => {
            if input.len() == 0 || (stops && (input[0] == b'?' || input[0] == b'#')) {
                return 0;
            }
        }
        _ => {}
    }
    parse_path(out, path_start, kind, input, stops)
}

/// Writes a path that isn't made of segments, as in `mailto:`, and gives where it ends.
pub fn parse_opaque(out: &mut Vec<u8>, input: &[u8], stops: bool) -> usize
{
    let mut end = 0;
    while end < input.len() && !(stops && (input[end] == b'?' || input[end] == b'#')) {
        end += 1;
    }
    if end < input.len() && end > 0 && input[end - 1] == b' ' {
        // A space before the query or fragment would be lost when that is removed.
        encode(out, &input[..end - 1], table(Set::Controls));
        out.push(b'%');
        out.push(b'2');
        out.push(b'0');
    } else {
        encode(out, &input[..end], table(Set::Controls));
    }
    end
}

/// Without a host, a path that starts with two slashes needs `/.` before it, or it would read as
/// one. Gives where the path starts then.
pub fn mark(out: &mut Vec<u8>, path_start: usize) -> usize
{
    if at(out, path_start) == b'/' && at(out, path_start.saturating_add(1)) == b'/' {
        let path = part(&out, path_start, out.len());
        out.truncate(path_start);
        out.push(b'/');
        out.push(b'.');
        append(out, &path, 0, path.len());
        return path_start + 2;
    }
    path_start
}
