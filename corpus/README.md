# imferno test corpus

Small, complete IMF packages made by `imferno-builder` from recipes. Each
package either validates without errors (a preset) or breaks exactly one
rule (a mutation), so every rule imferno checks can be shown on a package.

- `recipes/presets/`: clean packages, one or more per application and edition.
- `recipes/mutations/<standard>-<edition>/`: one fault each, named after the rule.
- `recipes/volumes/`: packages on several volumes, written as `vol1/`, `vol2/`, …; the README.md of each says which findings to expect.
- `recipes/supplemental/`: a version file in `vf/` written with its original version in `ov/`, two packages validated together (`imferno validate vf --with ov`); the README.md in `vf/` says which findings to expect. Those under `supplemental/<standard>-<edition>/` break one rule that only shows across the two packages.
- `recipes/showcase/`: clean packages you can play: open a Track File with `ffplay picture_….mxf` or `ffplay audio_….mxf` (playing the CPL itself needs an ffmpeg built with IMF support): two seconds of a title card in JPEG 2000 (a committed codestream per set of coding parameters, see `crates/imferno-builder/showcase/`) and a tone on each audio channel in turn. Not in the playground.
- `rule-reasons.toml`: rules that have no package, with the reason.

## Build a package

A case is named by the path of its recipe here without `.toml`, such as
`presets/app2e2020-base` or
`mutations/st2067-2-2020/active-area-outside-display`. The same recipe and
builder version give the same bytes; each package says which recipe made it
by the recipe hash in its README and CPL Annotation.

```sh
cargo xtask build-case <case name>      # one package; the last part of the name is enough when unique
cargo xtask build-case --all            # every package
cargo xtask build-case --list           # list the cases
cargo xtask build-case --check          # which packages on disk an older builder made
```

Packages on disk are not rebuilt when the builder changes. One built by an
older builder can give findings the current one would not, so run `--check`
(or rebuild with `--all`) before you trust a package in `test-data/generated`.

Packages are written to `test-data/generated/<case name>/`. Each has a
`README.md`, listed in its Packing List, that says what the package is, what
to expect from it, and where it comes from. The playground on the docs site
builds the same packages in the browser.

## License and citation

MIT, like the rest of the repository: see [LICENSE](../LICENSE). The timed text
font that a few packages carry (those with a font resource, such as
`presets/app2e2020-ttfont`) is Monoid by Andreas Larsen, also under the MIT
License: see
[crates/imferno-builder/fonts/LICENSE-Monoid.txt](../crates/imferno-builder/fonts/LICENSE-Monoid.txt). When you
use or copy packages, keep their README.md (it carries the copyright and
license notice). To refer to a package, give its case name and recipe hash,
e.g. "imferno test corpus, case `presets/app2e2020-base`, recipe `…`".
Citation details are in
[CITATION.cff](../CITATION.cff).
