## Summary

<!-- What does this change and why? -->

## Checks

- [ ] `cargo fmt --all -- --check`
- [ ] `cargo clippy --workspace --all-targets --locked -- -D warnings`
- [ ] `cargo test --workspace --all-targets --locked`
- [ ] `cargo test --workspace --doc --locked`
- [ ] Rust 1.94.0 minimum-version CI job passes (`cargo test --workspace --all-targets --locked`)
- [ ] `cargo build --workspace --locked`
- [ ] Every commit has a DCO sign-off (`git commit -s`)
- [ ] No secrets, tokens, private keys or real mailbox data are included
- [ ] `docs/security/controls.md` is updated if security behaviour or control status changed
- [ ] No security control is claimed as implemented without code and tests

## Notes for reviewers

<!-- Security impact, dependency changes, or follow-up work. -->
