//! The library pointer: a plain file that names the device's one library
//! (data-model.md `Library pointer`). Rust makes and reads its bytes; Swift only
//! moves them. Anything but the exact format is unreadable, and kora never
//! rewrites a pointer it can't read.
//!
//! ```text
//! kora-library-pointer 1
//! <library id as 32 lowercase hexadecimal characters>
//! creating | created
//! [notice started-again]
//! ```
//!
//! Every line ends with a line feed.

/// The pointer's first word.
const MARKER: &str = "kora-library-pointer";
/// The format this build writes and reads. A higher one is a newer kora's.
const VERSION: u32 = 1;
const CREATING: &str = "creating";
const CREATED: &str = "created";
const NOTICE: &str = "notice started-again";

/// What the pointer says (data-model.md `PointerRead.kind`).
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PointerKind {
    /// No pointer.
    None,
    /// Not the exact format, or not readable.
    Unreadable,
    /// Made by a newer kora.
    Newer,
    /// A first creation began and isn't finished.
    Creating,
    /// The library was made.
    Created,
}

/// The state a pointer records.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum PointerState {
    Creating,
    Created,
}

/// A pointer, read (data-model.md `PointerRead`). Its id isn't secret, but
/// `Debug` doesn't print it.
#[derive(Clone, Copy, PartialEq, Eq, Hash)]
pub struct PointerRead {
    pub kind: PointerKind,
    /// Only for `Creating` and `Created`.
    pub library_id: Option<[u8; 16]>,
    /// The pointer carries the startup notice that kora started again.
    pub started_again: bool,
}

impl std::fmt::Debug for PointerRead {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.debug_struct("PointerRead")
            .field("kind", &self.kind)
            .field("started_again", &self.started_again)
            .finish_non_exhaustive()
    }
}

impl PointerRead {
    fn of(kind: PointerKind) -> Self {
        PointerRead {
            kind,
            library_id: None,
            started_again: false,
        }
    }
}

/// Read a pointer's bytes; `None` when there is no pointer. Bad bytes are
/// `Unreadable`, never an error.
pub fn read_pointer(bytes: Option<&[u8]>) -> PointerRead {
    let Some(bytes) = bytes else {
        return PointerRead::of(PointerKind::None);
    };
    parse(bytes).unwrap_or(PointerRead::of(PointerKind::Unreadable))
}

fn parse(bytes: &[u8]) -> Option<PointerRead> {
    let text = std::str::from_utf8(bytes).ok()?;
    let mut lines = text.strip_suffix('\n')?.split('\n');
    let version = lines.next()?.strip_prefix(MARKER)?.strip_prefix(' ')?;
    if version.is_empty() || !version.bytes().all(|b| b.is_ascii_digit()) {
        return None;
    }
    if version.len() > 1 && version.starts_with('0') {
        return None;
    }
    match version.parse::<u32>() {
        Ok(VERSION) => {}
        // A newer kora's format: nothing after the first line is read.
        Ok(newer) if newer > VERSION => return Some(PointerRead::of(PointerKind::Newer)),
        Err(_) => return Some(PointerRead::of(PointerKind::Newer)),
        Ok(_) => return None,
    }
    let library_id = hex_id(lines.next()?)?;
    let kind = match lines.next()? {
        CREATING => PointerKind::Creating,
        CREATED => PointerKind::Created,
        _ => return None,
    };
    let started_again = match lines.next() {
        None => false,
        Some(NOTICE) => true,
        Some(_) => return None,
    };
    if lines.next().is_some() {
        return None;
    }
    Some(PointerRead {
        kind,
        library_id: Some(library_id),
        started_again,
    })
}

fn hex_id(text: &str) -> Option<[u8; 16]> {
    let digits = text.as_bytes();
    if digits.len() != 32 {
        return None;
    }
    let value = |b: u8| match b {
        b'0'..=b'9' => Some(b - b'0'),
        b'a'..=b'f' => Some(b - b'a' + 10),
        _ => None,
    };
    let mut id = [0; 16];
    let (pairs, _) = digits.as_chunks::<2>();
    for (byte, [high, low]) in id.iter_mut().zip(pairs) {
        *byte = value(*high)? << 4 | value(*low)?;
    }
    Some(id)
}

/// The library id as 32 lowercase hexadecimal characters: its folder's name
/// and its pointer's second line.
pub(crate) fn hex(id: &[u8; 16]) -> String {
    id.iter().map(|byte| format!("{byte:02x}")).collect()
}

/// A pointer's bytes. The only writer of the format.
pub fn pointer_bytes(library_id: &[u8; 16], state: PointerState, started_again: bool) -> Vec<u8> {
    let state = match state {
        PointerState::Creating => CREATING,
        PointerState::Created => CREATED,
    };
    let mut text = format!("{MARKER} {VERSION}\n{}\n{state}\n", hex(library_id));
    if started_again {
        text.push_str(NOTICE);
        text.push('\n');
    }
    text.into_bytes()
}
