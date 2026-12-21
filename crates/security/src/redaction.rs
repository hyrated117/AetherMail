// Copyright © 2026 AetherMail Contributors
// SPDX-License-Identifier: Apache-2.0

//! Redaction wrapper for private values in debug and diagnostic output.

use std::fmt;

/// A private value that never prints its contents through `Debug` or `Display`.
///
/// The wrapped value is deliberately not exposed through a formatting trait.
/// Code that needs the value must call [`Redacted::expose`] at the point of use.
#[derive(Clone, PartialEq, Eq)]
pub struct Redacted<T>(T);

impl<T> Redacted<T> {
    /// Wrap a private value.
    pub const fn new(value: T) -> Self {
        Self(value)
    }

    /// Borrow the inner value at the point of use.
    pub const fn expose(&self) -> &T {
        &self.0
    }
}

impl<T> fmt::Debug for Redacted<T> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("Redacted([REDACTED])")
    }
}

impl<T> fmt::Display for Redacted<T> {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("[REDACTED]")
    }
}

#[cfg(test)]
mod tests {
    use super::Redacted;
    use std::fmt::Debug;

    #[test]
    fn private_values_are_redacted_in_debug_and_display() {
        let secret = Redacted::new("password=super-secret-token");
        assert_eq!(format!("{secret:?}"), "Redacted([REDACTED])");
        assert_eq!(format!("{secret}"), "[REDACTED]");
        assert!(!format!("{secret:?}").contains("super-secret-token"));
        assert_eq!(secret.expose(), &"password=super-secret-token");
    }

    #[test]
    fn nested_debug_structures_do_not_leak() {
        #[derive(Debug)]
        struct Event {
            label: &'static str,
            value: Redacted<&'static str>,
        }

        let event = Event {
            label: "login",
            value: Redacted::new("oauth-refresh-token-value"),
        };
        let rendered = format!("{event:?}");
        assert_eq!(event.label, "login");
        assert_eq!(event.value.expose(), &"oauth-refresh-token-value");
        assert!(rendered.contains("login"));
        assert!(rendered.contains("[REDACTED]"));
        assert!(!rendered.contains("oauth-refresh-token-value"));
    }
}
