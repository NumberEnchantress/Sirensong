//! The phone's network, as Android reports it: whether the connection in
//! use is metered (mobile data, a hotspot) or not (Wi-Fi). fastframe-power
//! reads that on every computer but not on Android, so the activity tells
//! it here, and only when the app may read the network state. Until then
//! nothing is known, and what downloads on its own (full copies) is neither
//! offered nor read.

use std::sync::atomic::{AtomicU8, Ordering};

/// What the phone last said about its connection.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Connection {
    /// The app can't read the network state, or hasn't heard yet.
    Unknown,
    /// No connection to the internet.
    None,
    /// A connection that costs nothing per byte, such as Wi-Fi.
    Unmetered,
    /// A connection charged by use, such as mobile data.
    Metered,
}

impl Connection {
    fn from_code(code: u8) -> Self {
        match code {
            1 => Self::None,
            2 => Self::Unmetered,
            3 => Self::Metered,
            _ => Self::Unknown,
        }
    }

    fn code(self) -> u8 {
        match self {
            Self::Unknown => 0,
            Self::None => 1,
            Self::Unmetered => 2,
            Self::Metered => 3,
        }
    }
}

static CONNECTION: AtomicU8 = AtomicU8::new(0);

/// Records what Android says about the connection. Called from the
/// activity's network callback, on any thread.
pub fn set(connection: Connection) {
    CONNECTION.store(connection.code(), Ordering::Relaxed);
}

/// What Android last said about the connection.
pub fn connection() -> Connection {
    Connection::from_code(CONNECTION.load(Ordering::Relaxed))
}

/// Whether downloads that start on their own wait: on a phone, unless the
/// connection is known to be free. On a computer this adds nothing to what
/// fastframe-power reports.
pub fn downloads_wait() -> bool {
    downloads_wait_for(super::panes::enabled(), connection())
}

fn downloads_wait_for(phone: bool, connection: Connection) -> bool {
    phone && connection != Connection::Unmetered
}

/// Whether the phone can tell Wi-Fi from mobile data at all, so a reader
/// that must wait for Wi-Fi could. False on a computer, where it isn't
/// asked.
pub fn known() -> bool {
    connection() != Connection::Unknown
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn a_phone_downloads_on_its_own_only_over_a_free_connection() {
        for (connection, waits) in [
            (Connection::Unknown, true),
            (Connection::None, true),
            (Connection::Metered, true),
            (Connection::Unmetered, false),
        ] {
            assert_eq!(
                downloads_wait_for(true, connection),
                waits,
                "{connection:?}"
            );
            assert!(
                !downloads_wait_for(false, connection),
                "a computer: {connection:?}"
            );
        }
    }

    #[test]
    fn every_connection_survives_its_code() {
        for connection in [
            Connection::Unknown,
            Connection::None,
            Connection::Unmetered,
            Connection::Metered,
        ] {
            assert_eq!(Connection::from_code(connection.code()), connection);
        }
        assert_eq!(Connection::from_code(9), Connection::Unknown);
    }
}
