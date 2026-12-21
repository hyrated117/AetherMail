// Copyright © 2026 AetherMail Contributors
// SPDX-License-Identifier: Apache-2.0

//! Safe conversion of user text into an FTS5 MATCH expression.

/// Build a MATCH expression from literal search terms.
///
/// Each whitespace-separated term is quoted and joined with `AND`. This keeps
/// FTS5 operators and punctuation from becoming query syntax. Terms with no
/// letters or digits are ignored. An empty result means there is nothing to
/// search for.
pub(crate) fn build_match_query(input: &str) -> Option<String> {
    let mut terms = Vec::new();

    for raw in input.split_whitespace() {
        let escaped = raw.replace('"', "\"\"");
        if escaped.chars().any(char::is_alphanumeric) {
            terms.push(format!("\"{escaped}\""));
        }
    }

    if terms.is_empty() {
        None
    } else {
        Some(terms.join(" AND "))
    }
}

#[cfg(test)]
mod tests {
    use super::build_match_query;

    #[test]
    fn empty_input_has_no_query() {
        assert_eq!(build_match_query("   "), None);
        assert_eq!(build_match_query("\" - *"), None);
    }

    #[test]
    fn terms_are_quoted_and_joined() {
        assert_eq!(
            build_match_query("invoice contract").as_deref(),
            Some("\"invoice\" AND \"contract\"")
        );
    }

    #[test]
    fn quotes_are_escaped() {
        assert_eq!(
            build_match_query("foo\"bar").as_deref(),
            Some("\"foo\"\"bar\"")
        );
    }
}
