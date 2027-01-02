//! File paths, as the system that this is compiled for has them: Unix or Windows.

use std::path::{Path, PathBuf};

use crate::percent::decode;
use crate::{Host, Url};

impl Url {
    /// The `file:` URL of an absolute path. On Windows, the path has to start with a drive or with the
    /// server and share of a network path, and has to be Unicode.
    #[allow(clippy::result_unit_err)]
    pub fn from_file_path<P: AsRef<Path>>(path: P) -> Result<Url, ()> {
        let path = path.as_ref();
        if !path.is_absolute() {
            return Err(());
        }
        let mut url = Url::parse("file:///").map_err(|_| ())?;
        system::write(&mut url, path)?;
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

    /// The path that this URL stands for, whatever its scheme, if it names no host. On Windows, the host of
    /// a `file:` URL is the server of a network path.
    #[allow(clippy::result_unit_err)]
    pub fn to_file_path(&self) -> Result<PathBuf, ()> {
        system::read(self)
    }
}

#[cfg(not(windows))]
mod system {
    use std::ffi::OsStr;
    use std::os::unix::ffi::OsStrExt;

    use super::*;

    pub fn write(url: &mut Url, path: &Path) -> Result<(), ()> {
        // The first component is the root.
        let names: Vec<&[u8]> = path.components().skip(1).map(|c| c.as_os_str().as_bytes()).collect();
        url.core.set_names(names.as_slice());
        Ok(())
    }

    pub fn read(url: &Url) -> Result<PathBuf, ()> {
        let segments = url.path_segments().ok_or(())?;
        if !matches!(url.host(), None | Some(Host::Domain("localhost"))) {
            return Err(());
        }
        let mut bytes: Vec<u8> = Vec::with_capacity(url.path().len() + 1);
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

#[cfg(windows)]
mod system {
    use std::path::{Component, Prefix};

    use super::*;

    pub fn write(url: &mut Url, path: &Path) -> Result<(), ()> {
        let mut components = path.components();
        let Some(Component::Prefix(prefix)) = components.next() else {
            return Err(());
        };
        let drive;
        let mut names: Vec<&[u8]> = Vec::new();
        match prefix.kind() {
            Prefix::Disk(letter) | Prefix::VerbatimDisk(letter) => {
                drive = [letter, b':'];
                names.push(&drive);
            }
            Prefix::UNC(server, share) | Prefix::VerbatimUNC(server, share) => {
                let server = server.to_str().ok_or(())?;
                if server.is_empty() {
                    return Err(());
                }
                url.core.set_host(server.as_bytes()).map_err(|_| ())?;
                names.push(share.to_str().ok_or(())?.as_bytes());
            }
            _ => return Err(()),
        }
        let is_drive = !url.has_host();
        for component in components {
            if component != Component::RootDir {
                names.push(component.as_os_str().to_str().ok_or(())?.as_bytes());
            }
        }
        // A drive letter ends with a slash.
        if is_drive && names.len() == 1 {
            names.push(b"");
        }
        url.core.set_names(&names);
        Ok(())
    }

    pub fn read(url: &Url) -> Result<PathBuf, ()> {
        let mut segments = url.path_segments().ok_or(())?;
        let mut text = String::with_capacity(url.as_str().len());
        match url.host() {
            None | Some(Host::Domain("localhost")) => {
                // The drive, whose colon may be escaped
                let first = segments.next().ok_or(())?;
                let [letter, colon @ ..] = first.as_bytes() else {
                    return Err(());
                };
                if !letter.is_ascii_alphabetic() || !matches!(colon, b":" | b"%3a" | b"%3A") {
                    return Err(());
                }
                text.push(*letter as char);
                text.push(':');
            }
            Some(_) if url.scheme() == "file" => {
                text.push_str(r"\\");
                text.push_str(url.host_str().unwrap_or(""));
            }
            _ => return Err(()),
        }
        for segment in segments {
            text.push('\\');
            text.push_str(&String::from_utf8(decode(segment.as_bytes())).map_err(|_| ())?);
        }
        Ok(PathBuf::from(text))
    }
}
