use std::sync::atomic::{AtomicUsize, Ordering};

use crate::Url;
use crate::host::Host;
use crate::parser::default_port;

/// The origin of a URL: its scheme, host and port, or nothing that can be compared.
#[derive(Clone, Debug, PartialEq, Eq, Hash)]
pub enum Origin {
    /// Its number is its own, so it equals only its clones.
    Opaque(usize),
    Tuple(String, Host<String>, u16),
}

static NEXT_OPAQUE: AtomicUsize = AtomicUsize::new(0);

impl Origin {
    pub fn new_opaque() -> Origin {
        Origin::Opaque(NEXT_OPAQUE.fetch_add(1, Ordering::SeqCst))
    }

    pub(crate) fn of(url: &Url) -> Origin {
        if url.scheme() == "blob" {
            return match Url::parse(url.path()) {
                Ok(inner) if matches!(inner.scheme(), "http" | "https" | "file") => {
                    Origin::of(&inner)
                }
                _ => Origin::new_opaque(),
            };
        }
        match (url.host_owned(), default_port(url.scheme())) {
            (Some(host), Some(port)) => {
                Origin::Tuple(url.scheme().to_string(), host, url.port().unwrap_or(port))
            }
            _ => Origin::new_opaque(),
        }
    }

    pub fn is_tuple(&self) -> bool {
        matches!(self, Origin::Tuple(..))
    }

    /// `scheme://host:port` without the scheme's own port, or `null`.
    pub fn ascii_serialization(&self) -> String {
        match self {
            Origin::Opaque(_) => "null".to_string(),
            Origin::Tuple(scheme, host, port) => {
                if default_port(scheme.as_str()) == Some(*port) {
                    format!("{scheme}://{host}")
                } else {
                    format!("{scheme}://{host}:{port}")
                }
            }
        }
    }
}
