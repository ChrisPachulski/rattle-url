//! File paths, as Unix has them.

use std::ffi::OsStr;
use std::os::unix::ffi::OsStrExt;
use std::path::{Path, PathBuf};

use crate::percent::decode;
use crate::{Host, Url};

impl Url {
    /// The `file:` URL of an absolute path.
    #[allow(clippy::result_unit_err)]
    pub fn from_file_path<P: AsRef<Path>>(path: P) -> Result<Url, ()> {
        let path = path.as_ref();
        if !path.is_absolute() {
            return Err(());
        }
        let mut url = Url::parse("file:///").map_err(|_| ())?;
        // The first component is the root.
        for component in path.components().skip(1) {
            url.core.push_segment(component.as_os_str().as_bytes());
        }
        Ok(url)
    }

    /// The same with a slash at its end, so that it can be the base of what is in that directory.
    #[allow(clippy::result_unit_err)]
    pub fn from_directory_path<P: AsRef<Path>>(path: P) -> Result<Url, ()> {
        let mut url = Url::from_file_path(path)?;
        if !url.as_str().ends_with('/') {
            url.core.push_segment(b"");
        }
        Ok(url)
    }

    /// The path that this URL stands for, whatever its scheme, if it names no host.
    #[allow(clippy::result_unit_err)]
    pub fn to_file_path(&self) -> Result<PathBuf, ()> {
        let segments = self.path_segments().ok_or(())?;
        if !matches!(self.host(), None | Some(Host::Domain("localhost"))) {
            return Err(());
        }
        let mut bytes: Vec<u8> = Vec::with_capacity(self.path().len() + 1);
        for segment in segments {
            bytes.push(b'/');
            bytes.extend_from_slice(decode(segment.as_bytes()).as_slice());
        }
        // A drive letter ends with a slash.
        let len = bytes.len();
        if len > 2 && bytes[len - 2].is_ascii_alphabetic() && matches!(bytes[len - 1], b':' | b'|') {
            bytes.push(b'/');
        }
        Ok(PathBuf::from(OsStr::from_bytes(bytes.as_slice())))
    }
}
