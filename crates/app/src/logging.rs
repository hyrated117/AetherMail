// Copyright © 2026 AetherMail Contributors
// SPDX-License-Identifier: Apache-2.0

//! Structured logging setup and diagnostic redaction helpers.

use std::fmt;

use tracing::Level;
use tracing_subscriber::fmt as tracing_fmt;

/// Error from initializing the global tracing subscriber.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct LoggingError;

impl fmt::Display for LoggingError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str("structured logging is already initialized")
    }
}

impl std::error::Error for LoggingError {}

/// Initialize structured logging to standard error.
///
/// Callers must never pass passwords, tokens, API keys, email bodies,
/// attachments or private prompts to a tracing field. Use
/// [`Redacted`](aethermail_security::Redacted) for any private diagnostic value.
pub fn init_logging() -> Result<(), LoggingError> {
    tracing_fmt()
        .with_writer(std::io::stderr)
        .with_ansi(false)
        .with_target(false)
        .with_max_level(Level::INFO)
        .try_init()
        .map_err(|_| LoggingError)
}

/// Record a fixed, non-sensitive startup diagnostic event.
pub fn record_started(mode: &str, locale: &str, message_count: usize) {
    tracing::info!(
        event = "app_started",
        mode = mode,
        locale = locale,
        messages = message_count,
        "application started"
    );
}

#[cfg(test)]
mod tests {
    use super::record_started;
    use aethermail_security::Redacted;
    use std::io;
    use std::sync::{Arc, Mutex};
    use tracing::info;
    use tracing_subscriber::fmt::MakeWriter;

    #[derive(Clone)]
    struct BufferWriter(Arc<Mutex<Vec<u8>>>);

    struct BufferGuard {
        buffer: Arc<Mutex<Vec<u8>>>,
    }

    impl io::Write for BufferGuard {
        fn write(&mut self, bytes: &[u8]) -> io::Result<usize> {
            self.buffer
                .lock()
                .expect("buffer lock")
                .extend_from_slice(bytes);
            Ok(bytes.len())
        }

        fn flush(&mut self) -> io::Result<()> {
            Ok(())
        }
    }

    impl<'a> MakeWriter<'a> for BufferWriter {
        type Writer = BufferGuard;

        fn make_writer(&'a self) -> Self::Writer {
            BufferGuard {
                buffer: Arc::clone(&self.0),
            }
        }
    }

    #[test]
    fn structured_log_redacts_private_values() {
        let buffer = Arc::new(Mutex::new(Vec::new()));
        let writer = BufferWriter(Arc::clone(&buffer));
        let subscriber = tracing_subscriber::fmt()
            .with_writer(writer)
            .with_ansi(false)
            .finish();
        tracing::subscriber::with_default(subscriber, || {
            info!(
                password = %Redacted::new("password-secret-value"),
                token = ?Redacted::new("oauth-token-secret-value"),
                body = %Redacted::new("private email body"),
                "diagnostic"
            );
        });
        let output = String::from_utf8(buffer.lock().expect("buffer lock").clone())
            .expect("utf-8 log output");
        assert!(output.contains("diagnostic"));
        assert!(output.contains("[REDACTED]"));
        assert!(!output.contains("password-secret-value"));
        assert!(!output.contains("oauth-token-secret-value"));
        assert!(!output.contains("private email body"));
    }

    #[test]
    fn diagnostic_event_has_fixed_safe_fields() {
        let label: &str = "standard";
        let rendered = format!("{:?}", Redacted::new(label));
        assert_eq!(rendered, "Redacted([REDACTED])");
        let buffer = Arc::new(Mutex::new(Vec::new()));
        let writer = BufferWriter(Arc::clone(&buffer));
        let subscriber = tracing_subscriber::fmt()
            .with_writer(writer)
            .with_ansi(false)
            .finish();
        tracing::subscriber::with_default(subscriber, || {
            record_started("standard", "en", 5);
        });
        let output = String::from_utf8(buffer.lock().expect("buffer lock").clone())
            .expect("utf-8 log output");
        assert!(output.contains("messages=5"));
        assert!(output.contains("application started"));
    }
}
