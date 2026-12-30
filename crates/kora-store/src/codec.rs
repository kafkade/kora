//! How library values become rows and back (data-model.md § Database schema):
//! addresses as canonical text parsed back with `FeedAddress::parse`, the
//! refresh codes, and the bounds SQLite's signed integers set.

use kora_library::model::{FailureReason, FeedAddress, LastRefresh, Stamped};

/// Why a value can't be written or read back.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub(crate) enum CodecError {
    /// A value to write is out of range: the batch is `Rejected`.
    OutOfRange,
    /// A stored value doesn't read back: the store can't be sure of its contents.
    Unreadable,
}

/// An unsigned value as SQLite's signed integer; above `i64::MAX` is refused.
pub(crate) fn int(value: u64) -> Result<i64, CodecError> {
    i64::try_from(value).map_err(|_| CodecError::OutOfRange)
}

pub(crate) fn uint(value: i64) -> Result<u64, CodecError> {
    u64::try_from(value).map_err(|_| CodecError::Unreadable)
}

pub(crate) fn opt_int(value: Option<u64>) -> Result<Option<i64>, CodecError> {
    value.map(int).transpose()
}

pub(crate) fn opt_uint(value: Option<i64>) -> Result<Option<u64>, CodecError> {
    value.map(uint).transpose()
}

pub(crate) fn address(address: &FeedAddress) -> &str {
    address.expose_canonical()
}

pub(crate) fn read_address(text: &str) -> Result<FeedAddress, CodecError> {
    let address = FeedAddress::parse(text).map_err(|_| CodecError::Unreadable)?;
    if address.expose_canonical() == text {
        Ok(address)
    } else {
        Err(CodecError::Unreadable)
    }
}

/// `refresh_state`, `refresh_reason` and `refresh_status` (data-model.md
/// § Codes). Stored numbers never change meaning.
pub(crate) fn refresh(last: LastRefresh) -> (i64, Option<i64>, Option<i64>) {
    match last {
        LastRefresh::NeverRead => (0, None, None),
        LastRefresh::Succeeded => (1, None, None),
        LastRefresh::Failed(reason) => {
            let (code, status) = match reason {
                FailureReason::Offline => (1, None),
                FailureReason::Unreachable => (2, None),
                FailureReason::TimedOut => (3, None),
                FailureReason::HttpStatus(status) => (4, Some(i64::from(status))),
                FailureReason::TooLarge => (5, None),
                FailureReason::TooManyRedirects => (6, None),
                FailureReason::Malformed => (7, None),
                FailureReason::Unsupported => (8, None),
                FailureReason::Encoding => (9, None),
            };
            (2, Some(code), status)
        }
    }
}

pub(crate) fn read_refresh(
    state: i64,
    reason: Option<i64>,
    status: Option<i64>,
) -> Result<LastRefresh, CodecError> {
    let reason = match (state, reason, status) {
        (0, None, None) => return Ok(LastRefresh::NeverRead),
        (1, None, None) => return Ok(LastRefresh::Succeeded),
        (2, Some(4), Some(status)) => {
            FailureReason::HttpStatus(u16::try_from(status).map_err(|_| CodecError::Unreadable)?)
        }
        (2, Some(code), None) => match code {
            1 => FailureReason::Offline,
            2 => FailureReason::Unreachable,
            3 => FailureReason::TimedOut,
            5 => FailureReason::TooLarge,
            6 => FailureReason::TooManyRedirects,
            7 => FailureReason::Malformed,
            8 => FailureReason::Unsupported,
            9 => FailureReason::Encoding,
            _ => return Err(CodecError::Unreadable),
        },
        _ => return Err(CodecError::Unreadable),
    };
    Ok(LastRefresh::Failed(reason))
}

/// A stamped register as its counter and value columns.
pub(crate) fn stamped<T, U>(
    register: &Option<Stamped<T>>,
    value: impl FnOnce(&T) -> Result<U, CodecError>,
) -> Result<(Option<i64>, Option<U>), CodecError> {
    match register {
        None => Ok((None, None)),
        Some(stamped) => Ok((Some(int(stamped.counter)?), Some(value(&stamped.value)?))),
    }
}

pub(crate) fn read_stamped<T, U>(
    counter: Option<i64>,
    value: Option<U>,
    read: impl FnOnce(U) -> Result<T, CodecError>,
) -> Result<Option<Stamped<T>>, CodecError> {
    match (counter, value) {
        (None, None) => Ok(None),
        (Some(counter), Some(value)) => Ok(Some(Stamped {
            counter: uint(counter)?,
            value: read(value)?,
        })),
        _ => Err(CodecError::Unreadable),
    }
}

pub(crate) fn read_bool(value: i64) -> Result<bool, CodecError> {
    match value {
        0 => Ok(false),
        1 => Ok(true),
        _ => Err(CodecError::Unreadable),
    }
}

pub(crate) fn id(bytes: Vec<u8>) -> Result<[u8; 16], CodecError> {
    bytes.try_into().map_err(|_| CodecError::Unreadable)
}
