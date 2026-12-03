## What and why

<!-- One or two plain sentences: what changes and why. -->

## Standard

<!-- For validation changes: standard, edition and clause, e.g. ST 2067-2:2020 §5.1.4. Shall → error, should → warning, can't decide → "not fully validated". -->

## Checklist

- [ ] A test that fails before the change and passes after it (a new rule has a test that asserts it fires)
- [ ] `cargo fmt --check`, `cargo clippy --workspace --all-targets -- -D warnings`, `cargo test --workspace`
- [ ] Docs build (`cd docs && npm run build`, which runs `cargo xtask generate-docs` first) passes
- [ ] Requirement statuses updated in `crates/imferno-core/src/requirements/` if coverage changed
