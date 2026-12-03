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

The documentation site lives in `docs/`. The text of its pages is MDX you
edit directly: the standards page (`docs/docs/reference/standards.mdx`), the page
of each standard (`docs/docs/templates/standard.mdx` and `edition.mdx`), the rule
codes (`docs/docs/reference/codes.mdx`) and the testing guide
(`docs/docs/guide/testing.mdx`). The tables and numbers in them come from data
that `cargo xtask generate-docs` writes from the rule catalogue, the
requirement lists and the tests. That data is not committed; `npm run dev`
and `npm run build` generate it first:

```bash
cd docs && npm install
npm run dev                      # or: npm run build
cargo xtask build-docs           # also rebuilds the WASM module (needs wasm-pack)
```

## Test packages

Many tests use small IMF packages that `imferno-builder` writes on the fly.
To get one on disk, to open it or drop it into the playground:

```bash
cargo xtask build-case --list                  # the built-in presets
cargo xtask build-case app2e2020-uhd-pcm51     # one preset (--seed N for another seed)
cargo xtask build-case --all --validate        # every preset and recipe, then validate each
```

Packages go to `test-data/generated/<case ID>/` (`--out DIR` for another
place); that folder is not committed.

A package is described by a recipe, a short TOML file: the edition, the
Track Files, the CPLs and any deliberate fault (a mutation). Its case ID is
the recipe's name plus the first 8 hex digits of a hash of the recipe, such
as `app2e2020-base-8b3dd26c`. The same recipe always gives the same ID and
the same bytes, so a case ID in a failing test is enough to rebuild the
package. The recipes live under `corpus/recipes/`, the file name being the
case ID: the presets in `presets/<case ID>.toml`, and the requirement
mutations (one per rule, breaking only that rule) in
`mutations/<spec>-<edition>/<rule>-<hash>.toml`, the rule name in
kebab-case, such as
`mutations/st2067-2-2020/application-identification-duplicate-c2b3efe7.toml`.
Build one with `cargo xtask build-case <case ID>` (it is found in any
folder) or by its path. After changing a
preset or the builder format, run `cargo xtask build-case --write-recipes`;
`cargo test -p xtask` fails while the committed recipes are out of date.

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
