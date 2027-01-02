//! A parsed URL, and what can be read from it and changed in it.


use crate::fault::Fault;
use crate::form;
use crate::host::{self, Host};
use crate::parse;
use crate::path::{mark, parse_opaque, parse_path_start, shorten};
use crate::percent::encode;
use crate::sets::{Set, table};
use crate::text::{Kind, append, default_port, is_file, is_special, kind_of, part};

/// One text, and where its parts are:
/// `scheme://username:password@host:port/path?query#fragment`.
pub struct Url {
    pub(crate) text: Vec<u8>,
    /// At the `:`.
    pub(crate) scheme_end: usize,
    pub(crate) username_end: usize,
    pub(crate) host_start: usize,
    pub(crate) host_end: usize,
    pub(crate) path_start: usize,
    /// At the `?`, if there is a query.
    pub(crate) path_end: usize,
    /// At the `#`, if there is a fragment.
    pub(crate) query_end: usize,
    pub(crate) host: Host,
    pub(crate) port: Option<u16>,
}

/// What stands before a path, and where its parts are.
#[derive(Clone, Copy)]
pub struct Head {
    pub scheme_end: usize,
    pub username_end: usize,
    pub host_start: usize,
    pub host_end: usize,
    pub host: Host,
    pub port: Option<u16>,
}

impl Url {
    /// The text, without its checks: it is ASCII.
    fn view(&self, start: usize, end: usize) -> &str
    {
        let bytes = &self.text[start..end];
        unsafe { std::str::from_utf8_unchecked(bytes) }
    }

    pub fn as_str(&self) -> &str {
        let bytes = &self.text[..];
        unsafe { std::str::from_utf8_unchecked(bytes) }
    }

    pub fn copy(&self) -> Url {
        Url {
            text: part(&self.text, 0, self.text.len()),
            scheme_end: self.scheme_end,
            username_end: self.username_end,
            host_start: self.host_start,
            host_end: self.host_end,
            path_start: self.path_start,
            path_end: self.path_end,
            query_end: self.query_end,
            host: self.host,
            port: self.port,
        }
    }

    pub fn into_bytes(self) -> Vec<u8> {
        self.text
    }

    /// Scheme, user name, host (start and end), path (start and end) and query: where each ends.
    pub fn offsets(&self) -> [usize; 7] {
        [
            self.scheme_end,
            self.username_end,
            self.host_start,
            self.host_end,
            self.path_start,
            self.path_end,
            self.query_end,
        ]
    }

    pub fn scheme(&self) -> &str {
        self.view(0, self.scheme_end)
    }

    pub(crate) fn scheme_bytes(&self) -> &[u8] {
        &self.text[..self.scheme_end]
    }

    pub fn kind(&self) -> Kind {
        kind_of(self.scheme_bytes())
    }

    /// Whether `//` follows the scheme, and after it a user, a host and a port, which may be empty.
    pub fn has_authority(&self) -> bool
    {
        self.username_end != self.scheme_end + 1
    }

    /// User, host and port as they are written.
    pub fn authority(&self) -> &str {
        if self.has_authority() {
            self.view(self.scheme_end + 3, self.path_start)
        } else {
            ""
        }
    }

    /// Whether the path isn't made of segments, as with `data:` and `mailto:`.
    pub fn is_opaque(&self) -> bool {
        let next = self.scheme_end + 1;
        !(next < self.text.len() && self.text[next] == b'/')
    }

    pub fn username(&self) -> &str {
        if self.has_authority() {
            self.view(self.scheme_end + 3, self.username_end)
        } else {
            ""
        }
    }

    /// The text between the user name's colon and the `@`.
    pub fn password(&self) -> Option<&str> {
        // Between the name and the host stand `:`, the password and `@`.
        if self.host_start - self.username_end >= 2 {
            Some(self.view(self.username_end + 1, self.host_start - 1))
        } else {
            None
        }
    }

    pub fn host(&self) -> Host {
        self.host
    }

    pub fn host_text(&self) -> &str {
        self.view(self.host_start, self.host_end)
    }

    pub fn port(&self) -> Option<u16> {
        self.port
    }

    pub fn default_port(&self) -> Option<u16> {
        default_port(self.scheme_bytes())
    }

    pub fn path(&self) -> &str {
        self.view(self.path_start, self.path_end)
    }

    pub fn query(&self) -> Option<&str> {
        if self.path_end < self.query_end {
            Some(self.view(self.path_end + 1, self.query_end))
        } else {
            None
        }
    }

    pub fn fragment(&self) -> Option<&str> {
        let end = self.text.len();
        if self.query_end < end {
            Some(self.view(self.query_end + 1, end))
        } else {
            None
        }
    }

    /// Part of the text. What is out of order or past the end gives an empty part.
    pub fn slice(&self, start: usize, end: usize) -> &str {
        if start <= end && end <= self.text.len() { self.view(start, end) } else { "" }
    }

    // ---- Changes

    /// Where everything before the path ends, without the `/.` that only marks a path.
    pub(crate) fn head_end(&self) -> usize
    {
        if self.has_authority() { self.path_start } else { self.scheme_end + 1 }
    }

    pub(crate) fn head(&self) -> Head
    {
        Head {
            scheme_end: self.scheme_end,
            username_end: self.username_end,
            host_start: self.host_start,
            host_end: self.host_end,
            host: self.host,
            port: self.port,
        }
    }

    /// Puts `out` in place of everything before the path.
    fn replace_head(&mut self, out: Vec<u8>, head: Head)
    {
        let (old, path_end, query_end) = (self.path_start, self.path_end, self.query_end);
        let mut out = out;
        let mut start = out.len();
        append(&mut out, &self.text, old, self.text.len());
        if head.username_end == head.scheme_end + 1 {
            start = mark(&mut out, start);
        }
        *self = Url {
            text: out,
            scheme_end: head.scheme_end,
            username_end: head.username_end,
            host_start: head.host_start,
            host_end: head.host_end,
            path_start: start,
            path_end: path_end - old + start,
            query_end: query_end - old + start,
            host: head.host,
            port: head.port,
        };
    }

    /// The text up to the path's end, without a mark before it.
    fn up_to_path(&self) -> Vec<u8>
    {
        let mut out = part(&self.text, 0, self.head_end());
        append(&mut out, &self.text, self.path_start, self.path_end);
        out
    }

    /// Puts `out` in place of everything before the query. `start` is where its path starts.
    fn replace_path(&mut self, out: Vec<u8>, start: usize)
    {
        let mut out = out;
        let mut start = start;
        if !self.has_authority() {
            if out.len() == start {
                // An empty path would make this URL an opaque one.
                out.push(b'/');
            }
            start = mark(&mut out, start);
        }
        let end = out.len();
        append(&mut out, &self.text, self.path_end, self.text.len());
        self.query_end = self.query_end - self.path_end + end;
        self.path_start = start;
        self.path_end = end;
        self.text = out;
    }

    /// The path of a URL that isn't opaque.
    pub fn set_path(&mut self, path: &[u8]) {
        let start = self.head_end();
        let mut out = part(&self.text, 0, start);
        parse_path_start(&mut out, self.kind(), path, false);
        self.replace_path(out, start);
    }

    pub fn set_opaque_path(&mut self, path: &[u8]) {
        let end = self.scheme_end + 1;
        let mut out = part(&self.text, 0, end);
        if path.len() > 0 && path[0] == b'/' {
            out.push(b'%');
            out.push(b'2');
            out.push(b'F');
            parse_opaque(&mut out, &path[1..], false);
        } else {
            parse_opaque(&mut out, path, false);
        }
        let new = out.len();
        append(&mut out, &self.text, self.path_end, self.text.len());
        self.query_end = self.query_end - self.path_end + new;
        self.username_end = end;
        self.host_start = end;
        self.host_end = end;
        self.path_start = end;
        self.path_end = new;
        self.text = out;
    }

    /// Leaves the path `/`, or empty if it was.
    pub fn clear_path(&mut self) {
        if self.path_start == self.path_end {
            return;
        }
        let start = self.head_end();
        let mut out = part(&self.text, 0, start);
        out.push(b'/');
        self.replace_path(out, start);
    }

    /// Removes the path's last segment, and not the first slash.
    pub fn pop_segment(&mut self) {
        if self.path_end - self.path_start <= 1 {
            return;
        }
        let start = self.head_end();
        let mut out = self.up_to_path();
        if out.len() >= start {
            shorten(&mut out, start, Kind::Other);
            if out.len() == start {
                out.push(b'/');
            }
            self.replace_path(out, start);
        }
    }

    /// Removes the last segment if it is empty, as after a trailing slash.
    pub fn pop_empty_segment(&mut self) {
        let start = self.head_end();
        let mut out = self.up_to_path();
        let len = out.len();
        if len > start + 1 && out[len - 1] == b'/' {
            out.truncate(len - 1);
            self.replace_path(out, start);
        }
    }

    /// Adds a segment, whose slashes are escaped.
    pub fn push_segment(&mut self, segment: &[u8]) {
        let start = self.head_end();
        let mut out = self.up_to_path();
        if out.len() != start + 1 {
            out.push(b'/');
        }
        let set = if is_special(self.kind()) { Set::SpecialSegment } else { Set::Segment };
        if is_file(self.kind()) && out.len() == start + 1 && crate::text::is_drive(segment) {
            encode(&mut out, &segment[..1], table(set));
            out.push(b':');
        } else {
            encode(&mut out, segment, table(set));
        }
        if out.len() >= start {
            self.replace_path(out, start);
        }
    }

    /// Makes the path of these names, each after a slash. In a name only bytes are escaped, so a `..` stays one.
    pub fn set_names(&mut self, names: &[&[u8]]) {
        let start = self.head_end();
        let set = if is_special(self.kind()) { Set::SpecialSegment } else { Set::Segment };
        let mut out = part(&self.text, 0, start);
        let mut i = 0;
        while i < names.len() {
            out.push(b'/');
            encode(&mut out, names[i], table(set));
            i += 1;
        }
        if out.len() == start {
            out.push(b'/');
        }
        self.replace_path(out, start);
    }

    pub fn set_fragment(&mut self, fragment: Option<&[u8]>) {
        self.text.truncate(self.query_end);
        if let Some(fragment) = fragment {
            self.text.push(b'#');
            encode(&mut self.text, fragment, table(Set::Fragment));
        }
    }

    pub fn set_query(&mut self, query: Option<&[u8]>) {
        let after = part(&self.text, self.query_end, self.text.len());
        let set = if is_special(self.kind()) { Set::SpecialQuery } else { Set::Query };
        self.text.truncate(self.path_end);
        if let Some(query) = query {
            self.text.push(b'?');
            encode(&mut self.text, query, table(set));
        }
        self.query_end = self.text.len();
        append(&mut self.text, &after, 0, after.len());
    }

    /// Makes sure that there is a query, and empties it if `clear` says so.
    pub fn open_query(&mut self, clear: bool) {
        if clear || self.path_end == self.query_end {
            self.set_query(Some(&[]));
        }
    }

    /// Adds a name, and a value if there is one, to the query, as a form writes them.
    pub fn push_pair(&mut self, name: &[u8], value: Option<&[u8]>) {
        let after = part(&self.text, self.query_end, self.text.len());
        self.text.truncate(self.query_end);
        if self.query_end == self.path_end {
            self.text.push(b'?');
        } else if self.query_end - self.path_end > 1 {
            self.text.push(b'&');
        }
        form::encode(&mut self.text, name);
        if let Some(value) = value {
            self.text.push(b'=');
            form::encode(&mut self.text, value);
        }
        self.query_end = self.text.len();
        append(&mut self.text, &after, 0, after.len());
    }

    /// Whether this URL can have a user, a password and a port.
    pub fn takes_credentials(&self) -> bool {
        self.host_end > self.host_start && !is_file(self.kind())
    }

    /// The port, unless it is the scheme's own.
    pub fn set_port(&mut self, port: Option<u16>) {
        let mut head = self.head();
        head.port = match (port, self.default_port()) {
            (Some(one), Some(other)) if one == other => None,
            _ => port,
        };
        let mut out = part(&self.text, 0, self.host_end);
        push_port(&mut out, head.port);
        self.replace_head(out, head);
    }

    pub fn set_credentials(&mut self, name: &[u8], password: &[u8]) {
        let mut out = self.scheme_and_slashes();
        let username_end = push_credentials(&mut out, name, password);
        self.with_credentials(out, username_end);
    }

    /// The name stays as it is.
    pub fn set_password(&mut self, password: &[u8]) {
        let mut out = self.scheme_and_slashes();
        if self.has_authority() {
            append(&mut out, &self.text, self.scheme_end + 3, self.username_end);
        }
        let username_end = out.len();
        push_password(&mut out, username_end == self.scheme_end + 3, password);
        self.with_credentials(out, username_end);
    }

    /// The password stays as it is.
    pub fn set_username(&mut self, name: &[u8]) {
        let mut out = self.scheme_and_slashes();
        encode(&mut out, name, table(Set::Userinfo));
        let username_end = out.len();
        if self.host_start - self.username_end >= 2 {
            append(&mut out, &self.text, self.username_end, self.host_start);
        } else if username_end != self.scheme_end + 3 {
            out.push(b'@');
        }
        self.with_credentials(out, username_end);
    }

    /// `out` ends where the host starts.
    fn with_credentials(&mut self, out: Vec<u8>, username_end: usize)
    {
        let mut out = out;
        let mut head = self.head();
        head.username_end = username_end;
        head.host_start = out.len();
        append(&mut out, &self.text, self.host_start, self.host_end);
        head.host_end = out.len();
        push_port(&mut out, head.port);
        self.replace_head(out, head);
    }

    /// Reads `input` as a host and takes it.
    pub fn set_host(&mut self, input: &[u8]) -> Result<(), Fault> {
        let mut out = self.up_to_host();
        let start = out.len();
        let host = host::parse(&mut out, input, is_special(self.kind()))?;
        self.with_host(out, start, host);
        Ok(())
    }

    /// Takes an address as the host.
    pub fn set_address(&mut self, address: Host) {
        let mut out = self.up_to_host();
        let start = out.len();
        match &address {
            Host::Ipv4(address) => host::write_ipv4(&mut out, *address),
            Host::Ipv6(pieces) => host::write_ipv6(&mut out, pieces),
            _ => {}
        }
        self.with_host(out, start, address);
    }

    /// The scheme and `://`.
    fn scheme_and_slashes(&self) -> Vec<u8>
    {
        let mut out = part(&self.text, 0, self.scheme_end + 1);
        out.push(b'/');
        out.push(b'/');
        out
    }

    /// The text before the host, with the slashes of an authority.
    fn up_to_host(&self) -> Vec<u8>
    {
        if self.has_authority() {
            return part(&self.text, 0, self.host_start);
        }
        self.scheme_and_slashes()
    }

    /// `out` ends where the host does.
    fn with_host(&mut self, out: Vec<u8>, start: usize, host: Host)
    {
        let mut out = out;
        let mut head = self.head();
        if !self.has_authority() {
            head.username_end = start;
        }
        head.host_start = start;
        head.host_end = out.len();
        head.host = host;
        push_port(&mut out, head.port);
        self.replace_head(out, head);
    }

    /// Takes the user, the host and the port away. Only `file:` keeps its slashes.
    pub fn remove_host(&mut self) {
        let mut out = part(&self.text, 0, self.scheme_end + 1);
        if is_file(self.kind()) {
            out.push(b'/');
            out.push(b'/');
        }
        let end = out.len();
        let head = Head {
            scheme_end: self.scheme_end,
            username_end: end,
            host_start: end,
            host_end: end,
            host: Host::Empty,
            port: None,
        };
        if self.path_start == self.path_end {
            self.set_path(b"/");
        }
        self.replace_head(out, head);
    }

    /// Changes the scheme, if the URL means the same kind of thing after it. `scheme` is without its
    /// colon.
    pub fn set_scheme(&mut self, scheme: &[u8]) -> bool {
        match parse::scheme_length(scheme, true) {
            Some(len) if len == scheme.len() => {}
            _ => return false,
        }
        let mut out = parse::lower(scheme);
        let (new, old) = (kind_of(&out), self.kind());
        let has_credentials = self.host_start != self.username_end || self.username_end > self.scheme_end + 3;
        if is_special(new) != is_special(old)
            || (is_file(new) && (has_credentials || self.port.is_some()))
            || (is_special(new) && !is_file(new) && self.host_end == self.host_start)
        {
            return false;
        }
        let end = out.len();
        let shift = self.scheme_end;
        append(&mut out, &self.text, shift, self.host_end);
        let port = match (self.port, default_port(&out[..end])) {
            (Some(one), Some(other)) if one == other => None,
            (port, _) => port,
        };
        let head = Head {
            scheme_end: end,
            username_end: self.username_end - shift + end,
            host_start: self.host_start - shift + end,
            host_end: self.host_end - shift + end,
            host: self.host,
            port,
        };
        push_port(&mut out, port);
        self.replace_head(out, head);
        true
    }
}

/// Appends `:` and the port, if there is one.
pub(crate) fn push_port(out: &mut Vec<u8>, port: Option<u16>)
{
    if let Some(port) = port {
        out.push(b':');
        host::write_decimal(out, port);
    }
}

/// Appends a user name, a password and `@`, and gives where the name ends.
pub(crate) fn push_credentials(out: &mut Vec<u8>, name: &[u8], password: &[u8]) -> usize
{
    encode(out, name, table(Set::Userinfo));
    let username_end = out.len();
    push_password(out, name.len() == 0, password);
    username_end
}

fn push_password(out: &mut Vec<u8>, has_no_name: bool, password: &[u8])
{
    if password.len() > 0 {
        out.push(b':');
        encode(out, password, table(Set::Userinfo));
    }
    if password.len() > 0 || !has_no_name {
        out.push(b'@');
    }
}
