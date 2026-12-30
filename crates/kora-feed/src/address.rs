//! Validated, canonical feed addresses.
//!
//! A feed address can carry a credential (a private feed), so this type never
//! prints its full value: `Debug` shows only the host and whether the address
//! is private, and there is no `Display`. Read the canonical string with
//! [`FeedAddress::expose_canonical`].

use std::fmt;

use url::{ParseError, Url};

/// A validated `http` or `https` feed address in canonical form.
#[derive(Clone, PartialEq, Eq, Hash)]
pub struct FeedAddress {
    canonical: String,
    equivalence_key: String,
    host: String,
    private: bool,
}

/// Why an address was rejected. Never contains the address itself.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AddressError {
    Empty,
    Malformed,
    UnsupportedScheme,
    MissingHost,
}

impl FeedAddress {
    /// Validate and canonicalize an address entered by a listener or read from
    /// a file. Podcast link schemes (`feed:`, `itpc:`, `pcast:`, `podcast:`)
    /// map to the web address they stand for.
    pub fn parse(input: &str) -> Result<FeedAddress, AddressError> {
        let trimmed = input.trim();
        if trimmed.is_empty() {
            return Err(AddressError::Empty);
        }
        let candidate = map_podcast_scheme(trimmed);
        let mut url = Url::parse(&candidate).map_err(|error| match error {
            ParseError::EmptyHost => AddressError::MissingHost,
            _ => AddressError::Malformed,
        })?;
        if !matches!(url.scheme(), "http" | "https") {
            return Err(AddressError::UnsupportedScheme);
        }
        let host = match url.host_str() {
            Some(host) if !host.is_empty() => host.to_string(),
            _ => return Err(AddressError::MissingHost),
        };
        url.set_fragment(None);
        let canonical = url.to_string();
        let private = is_credential_bearing(&url);

        let mut key = url;
        key.set_scheme("https")
            .map_err(|_| AddressError::Malformed)?;
        let path = key.path().to_string();
        if path.len() > 1 && path.ends_with('/') {
            key.set_path(&path[..path.len() - 1]);
        }
        Ok(FeedAddress {
            canonical,
            equivalence_key: key.to_string(),
            host,
            private,
        })
    }

    /// Whether both addresses identify the same feed: same canonical address
    /// apart from `http`/`https` and one trailing slash.
    pub fn equivalent(&self, other: &FeedAddress) -> bool {
        self.equivalence_key == other.equivalence_key
    }

    /// Whether the address appears to carry a credential: user information, a
    /// credential-like query parameter, or a token-like path segment or query
    /// value. Private addresses are left out of exports unless the listener
    /// chooses to include them.
    pub fn is_private(&self) -> bool {
        self.private
    }

    /// The canonical address. It may contain a credential: don't log it.
    pub fn expose_canonical(&self) -> &str {
        &self.canonical
    }

    /// The same address with `https`, which is what kora retrieves. An `https`
    /// address is returned unchanged; the result is always equivalent to the
    /// original.
    pub fn secured(&self) -> FeedAddress {
        let Ok(mut url) = Url::parse(&self.canonical) else {
            return self.clone();
        };
        if url.scheme() == "https" || url.set_scheme("https").is_err() {
            return self.clone();
        }
        FeedAddress::parse(url.as_str()).unwrap_or_else(|_| self.clone())
    }

    /// The form two equivalent addresses share. It may contain a credential:
    /// use it only to compare or index addresses, and don't log it.
    pub fn equivalence_key(&self) -> &str {
        &self.equivalence_key
    }
}

impl fmt::Debug for FeedAddress {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.debug_struct("FeedAddress")
            .field("host", &self.host)
            .field("private", &self.private)
            .finish_non_exhaustive()
    }
}

impl fmt::Display for AddressError {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            AddressError::Empty => "the feed address is empty",
            AddressError::Malformed => "the feed address is not a valid web address",
            AddressError::UnsupportedScheme => "only http and https feed addresses are supported",
            AddressError::MissingHost => "the feed address has no host",
        })
    }
}

impl std::error::Error for AddressError {}

const CREDENTIAL_PARAMETERS: [&str; 15] = [
    "token",
    "key",
    "apikey",
    "api_key",
    "auth",
    "access_token",
    "secret",
    "password",
    "pass",
    "sig",
    "signature",
    "session",
    "uid",
    "subscriber",
    "private",
];

fn is_credential_bearing(url: &Url) -> bool {
    if !url.username().is_empty() || url.password().is_some() {
        return true;
    }
    let query_has_credential = url.query_pairs().any(|(name, value)| {
        CREDENTIAL_PARAMETERS
            .iter()
            .any(|candidate| name.eq_ignore_ascii_case(candidate))
            || is_token_like(&value)
    });
    query_has_credential
        || url
            .path_segments()
            .is_some_and(|mut segments| segments.any(is_token_like))
}

/// At least 16 characters of `[A-Za-z0-9_-]` mixing letters and digits.
fn is_token_like(value: &str) -> bool {
    value.len() >= 16
        && value
            .bytes()
            .all(|byte| byte.is_ascii_alphanumeric() || byte == b'-' || byte == b'_')
        && value.bytes().any(|byte| byte.is_ascii_alphabetic())
        && value.bytes().any(|byte| byte.is_ascii_digit())
}

fn map_podcast_scheme(input: &str) -> String {
    let lower = input.to_ascii_lowercase();
    if let Some(rest) = lower.strip_prefix("feed:")
        && (rest.starts_with("http://") || rest.starts_with("https://"))
    {
        return input["feed:".len()..].to_string();
    }
    for scheme in ["feed://", "itpc://", "pcast://", "podcast://"] {
        if lower.starts_with(scheme) {
            return format!("http://{}", &input[scheme.len()..]);
        }
    }
    input.to_string()
}
