# imferno test corpus

Small, complete IMF packages made by `imferno-builder` from recipes. Each
package either validates without errors (a preset) or breaks exactly one
rule (a mutation), so every rule imferno checks can be shown on a package.

- `recipes/presets/`: clean packages, one or more per application and edition.
- `recipes/mutations/<standard>-<edition>/`: one fault each, named after the rule.
- `recipes/volumes/`: packages on two volumes, written as `vol1/` and `vol2/`; the README.md of each says which findings to expect.
- `rule-reasons.toml`: rules that have no package, with the reason.

## Build a package

Each recipe is named by its case ID, `<name>-<hash>`. The hash covers the
recipe, and the same recipe and builder version give the same bytes.

```sh
cargo xtask build-case <case ID>        # one package
cargo xtask build-case --all            # every package
cargo xtask build-case --list           # list the cases
```

Packages are written to `test-data/generated/<case ID>/`. Each has a
`README.md`, listed in its Packing List, that says what the package is, what
to expect from it, and where it comes from. The playground on the docs site
builds the same packages in the browser.

## License and citation

MIT, like the rest of the repository: see [LICENSE](../LICENSE). When you
use or copy packages, keep their README.md (it carries the copyright and
license notice). To refer to a package, give its case ID, e.g. "imferno test
corpus, case `app2e2020-base-…`". Citation details are in
[CITATION.cff](../CITATION.cff).
