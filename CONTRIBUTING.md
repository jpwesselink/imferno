# Contributing

Thanks for helping. Bug reports, packages that imferno gets wrong, and
corrections to how a clause is read are the most useful contributions.

## Build and test

```bash
./scripts/fetch-test-data.sh   # MXF test fixtures (GitHub Release assets; cached once, linked into every checkout and worktree)
cargo fmt --all -- --check
cargo clippy --workspace --all-targets -- -D warnings
cargo test --workspace
```

The documentation site lives in `docs/`. The text of its pages is MDX you
edit directly: the standards page (`docs/content/reference/standards.mdx`), the page
of each standard (`docs/content/templates/standard.mdx` and `edition.mdx`), the rule
codes (`docs/content/reference/codes.mdx`) and the testing guide
(`docs/content/guide/testing.mdx`). The tables and numbers in them come from data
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
cargo xtask build-case --list                      # every case
cargo xtask build-case app2e2020-uhd-b12-pcm51     # one preset (--seed N for another seed)
cargo xtask build-case --all --validate            # every case, then validate each
```

A package is described by a recipe, a short TOML file: the edition, the
Track Files, the CPLs and any deliberate fault (a mutation). The recipes
live under `corpus/recipes/`, and a case is named by the path of its recipe
there without `.toml`: the presets as `presets/<preset>`, such as
`presets/app2e2020-base`, and the requirement mutations (one per rule,
breaking only that rule) as `mutations/<spec>-<edition>/<rule>`, the rule
name in kebab-case, such as
`mutations/st2067-2-2020/application-identification-duplicate`, and the
packages on several volumes as `volumes/<name>`, and the presets you
can play (a real picture and sound) as `showcase/<preset>`. The recipe
states that name in its `case` field, so the name is part of the recipe
and of its hash. Build one with `cargo xtask build-case <name>`; the last
part of the name is enough when no other case ends the same way.

A recipe and a builder format (`imferno_builder::FORMAT`) always give the
same bytes, so a case name and recipe hash in a failing test are enough to
rebuild the package. Its README and CPL Annotation give the case name, the
recipe hash and the builder format. `corpus/recipes/bytes.tsv` records the
SHA-256 of every case's files; a test fails when those bytes change while
the recipe hash and the builder format did not. When a builder change
changes bytes on purpose, raise `FORMAT`.

The essence says where it comes from as well: the MXF Identification set
names JP Wesselink and imferno-builder, each JPEG 2000 codestream has a
comment, and each default timed text document has `ttm:desc` and
`ttm:copyright` metadata and shows the same text as its subtitle. That
text names the builder format and the Track File's role path
(`trackfile/<role>/<hash>`), not the case: a Track File of one spec has the
same Id in every case that holds it, so it must have the same bytes there.

A case name, once committed, is never reused for a different package. A
mutation entry is named by its rule; when a second entry breaks the same
rule in the same folder, give it a name of its own with `.named(...)`, and
leave the names of the existing entries alone.

Packages go to `test-data/generated/<case name>/` (`--out DIR` for another
place), the same tree as the recipes; that folder is not committed and is
disposable. `--all` deletes everything in it and builds every case, and
building one case replaces its folder. build-case only does this in
`test-data/generated`, in an empty or missing folder, or in a folder it
made before (marked by a `.imferno-generated` file); it refuses any other
folder, and never writes into `/`, your home folder or a folder holding a
`.git`. After changing a preset, a mutation or the builder format, run
`cargo xtask build-case --write-recipes`; `cargo test -p xtask` fails while
the committed recipes or `bytes.tsv` are out of date.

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
