// Copyright © 2026 AetherMail Contributors
// SPDX-License-Identifier: Apache-2.0

//! AI provider interfaces for AetherMail AI.
//!
//! Phase 1 provides interfaces only. No local or remote provider is
//! implemented. AI remains denied by default by the security policy, and any
//! future provider must pass through the prompt firewall, policy checks, audit
//! events and user consent before it can run.

#![forbid(unsafe_code)]

use std::fmt;

/// An AI request. Prompts and context are private and must not be logged.
#[derive(Clone, PartialEq, Eq)]
pub struct AiRequest {
    /// User prompt text.
    pub prompt: String,
    /// Selected context supplied by the caller, never the whole mailbox.
    pub context: Vec<String>,
}

impl fmt::Debug for AiRequest {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("AiRequest")
            .field("prompt", &"[REDACTED]")
            .field("context_count", &self.context.len())
            .finish()
    }
}

/// An AI response. Output is validated separately before display.
#[derive(Clone, PartialEq, Eq)]
pub struct AiResponse {
    /// Generated text.
    pub text: String,
}

impl fmt::Debug for AiResponse {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter
            .debug_struct("AiResponse")
            .field("text", &"[REDACTED]")
            .finish()
    }
}

/// AI errors. These never fall back to a permissive provider.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum AiError {
    /// Policy denied AI use.
    DisabledByPolicy,
    /// No provider is implemented in Phase 1.
    ProviderNotImplemented,
}

impl fmt::Display for AiError {
    fn fmt(&self, formatter: &mut fmt::Formatter<'_>) -> fmt::Result {
        formatter.write_str(match self {
            Self::DisabledByPolicy => "AI use is denied by policy",
            Self::ProviderNotImplemented => "no AI provider is implemented in Phase 1",
        })
    }
}

impl std::error::Error for AiError {}

/// Interface for future local and remote AI providers.
pub trait AiProvider: Send + Sync {
    /// Run one request after the caller has completed policy, consent and
    /// prompt-firewall checks.
    fn complete(&self, request: &AiRequest) -> Result<AiResponse, AiError>;
}

/// Phase 1 provider that always returns an explicit error. It records no
/// network activity and accepts no mailbox access.
#[derive(Debug, Clone, Copy, Default)]
pub struct DisabledAiProvider;

impl AiProvider for DisabledAiProvider {
    fn complete(&self, _request: &AiRequest) -> Result<AiResponse, AiError> {
        Err(AiError::ProviderNotImplemented)
    }
}

#[cfg(test)]
mod tests {
    use super::{AiError, AiProvider, AiRequest, AiResponse, DisabledAiProvider};

    #[test]
    fn phase_one_provider_is_disabled() {
        let request = AiRequest {
            prompt: "summarise".to_owned(),
            context: vec!["selected context".to_owned()],
        };
        assert_eq!(
            DisabledAiProvider.complete(&request),
            Err(AiError::ProviderNotImplemented)
        );
    }

    #[test]
    fn requests_and_responses_redact_debug_output() {
        let request = AiRequest {
            prompt: "private prompt".to_owned(),
            context: vec!["private context".to_owned()],
        };
        let rendered = format!("{request:?}");
        assert!(!rendered.contains("private prompt"));
        assert!(!rendered.contains("private context"));
        assert!(rendered.contains("[REDACTED]"));

        let response = AiResponse {
            text: "private output".to_owned(),
        };
        assert_eq!(
            format!("{response:?}"),
            "AiResponse { text: \"[REDACTED]\" }"
        );
    }
}
