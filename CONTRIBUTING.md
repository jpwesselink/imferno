# Contributing

Thanks for helping. Bug reports, packages that imferno gets wrong, and
corrections to how a clause is read are the most useful contributions.

## Build and test

```bash
./scripts/fetch-test-data.sh   # MXF test fixtures (GitHub Release assets)
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

The documentation site lives in `docs/`. The Validation Codes page and the
Standards Coverage table are generated from the rule catalogue:

```bash
cargo xtask build-docs           # needs wasm-pack; or `cargo xtask generate-docs`
cd docs && npm ci && npx rspress build
```

## How changes are made

- **The spec text decides.** A rule cites the edition and clause it comes
  from, and is checked against exactly that edition's text. Do not borrow a
  requirement or a label from another edition. If a clause is unclear, say
  how you read it in the rule's interpretation and point to the text.
  Discussions in the SMPTE working groups (GitHub issues, plugfest
  findings) count as input for how a clause is read.
- **Test first.** Add a test that fails without the change: a fixture or a
  small CPL that shows the problem, then the fix.
- **One change per pull request.** A new rule, a fix or a docs change, not
  all three.
- **Plain descriptions.** Say what changed and why, in ordinary sentences.
  Cite the spec clause where it applies.

## Reporting a wrong finding

Open an issue with the finding (code and message), the edition and clause
it cites, and why you think the text says otherwise. A minimal package or
CPL that reproduces it helps most. Do not attach material you are not
allowed to share.

Security problems (a crash, hang or path escape on a crafted package) go
through [SECURITY.md](SECURITY.md), not public issues.
