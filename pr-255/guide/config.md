> For AI agents: the complete documentation index is available at /imferno/pr-255/llms.txt, the full documentation bundle is available at /imferno/pr-255/llms-full.txt.

# Configuration

imferno validates with sensible defaults, but every rule can be tuned via a rules config.

## Available severities

| Severity   | Meaning                                               |
| ---------- | ----------------------------------------------------- |
| `off`      | Rule is disabled entirely                             |
| `info`     | Informational — logged but does not affect compliance |
| `warn`     | Spec deviation that may still work in practice        |
| `error`    | Spec non-conformance                                  |
| `critical` | Package cannot be used                                |

## Rules config

Every finding names a rule and the edition of the spec that was applied
(`ST2067-3:2016:7.2/SegmentDuration`). A rules config maps keys to
severities; when several keys match a finding, the most specific wins:

| Key                             | Selects                                                                                                            |
| ------------------------------- | ------------------------------------------------------------------------------------------------------------------ |
| `ST2067-3:2016/SegmentDuration` | the rule in one edition (a full code such as `ST2067-3:2016:7.2/SegmentDuration`, copied from a report, works too) |
| `ST2067-3/SegmentDuration`      | the rule in every edition (the rule id)                                                                            |
| `SegmentDuration`               | every rule with that name, in any spec                                                                             |
| `ST2067-3:2016:*`               | every rule of one spec edition                                                                                     |
| `ST2067-3:*`                    | every rule of a spec                                                                                               |
| `source:XsdLayer`               | every finding of a source (`XsdLayer`, `ProseRule`, `EngineInternal`)                                              |

No other wildcards are supported. Keys that select nothing (typos, an edition
the rule does not have) are reported: as a warning on stderr by the CLI, and
in `ruleWarnings` of the `validate*` result (`rule_warnings` in Rust and the CLI's JSON). A package is compliant when no finding has
an effective severity of `error` or above, so lowering a rule to `warn` makes
validation looser on purpose.

### CLI

Create a `rules.json`:

```json
{
  "ST2067-2/SignatureIssuerName": "off",
  "ST2067-2:2020/FileNotFound": "critical"
}
```

```sh
imferno validate ./my-package --rules-config rules.json

# Or inline (repeatable)
imferno validate ./my-package --rule SegmentDuration=off --rule FileNotFound=critical
```

### Profiles in the playground

The playground on the home page keeps its rule settings as named profiles.
A profile is a rules config file: the same JSON object of key to severity
that `--rules-config` reads, nothing more.

- **Default** is built in and read-only: the playground's own settings
  (`FileNotFound` is `info`, as the samples have no MXF essence). Change a
  rule and use **Save as…** to keep the result under a name.

- **Save**, **Rename** and **Delete** act on the selected profile; "unsaved
  changes" shows when the rules differ from what is saved.

- Profiles are stored in the browser (`localStorage`). When the browser does
  not allow that, they last for the session only and the playground says so.

- **Download profile** saves `<name>.imferno.json`, which the CLI takes
  unchanged:

  ```sh
  imferno validate ./my-package --rules-config Strict-delivery.imferno.json
  ```

- **Import profile** reads such a file with the CLI's own parser (compiled to
  WebAssembly), asks for a name, and selects it. A key that selects no rule,
  edition or spec, or a severity that does not exist, is an error naming the
  key; the CLI only warns about unknown keys and goes on.

### Rust

Every rule is a typed `static` in its spec's table — no raw strings needed:

```rust
use imferno_core::catalogue::st2067_2::{self, St2067_2Edition};
use imferno_core::diagnostics::rules::{RulesConfig, RuleSeverity};
use imferno_core::package::{Imferno, ValidationOptions, read_dir};

let mut rules = RulesConfig::default();
// One edition only:
rules.set_in_edition(&st2067_2::FileNotFound, St2067_2Edition::V2020, RuleSeverity::Critical);
// Every edition:
rules.set(&st2067_2::ChecksumMismatch, RuleSeverity::Off);

let options = ValidationOptions {
    rules,
    ..Default::default()
};

let files = read_dir("/path/to/your.imp")?;
let report = Imferno::parse_and_validate(files, &options);
```

### WASM

Import the `codes` object (rule ids per spec) for autocomplete and typo protection:

```typescript
import { validatePackage, codes } from '@imferno/wasm';

const result = await validatePackage(files, null, {
    rules: {
        [codes.ST2067_2.FileNotFound]: 'critical',   // "ST2067-2/FileNotFound"
        [codes.ST2067_2.ChecksumMismatch]: 'off',
    },
});
```

### Node.js

```typescript
import { validatePackage, codes } from '@imferno/node';

const result = validatePackage({ path: './my-imp' }, {
    rules: {
        [codes.ST2067_21.AppIdMismatch]: 'error',
        [codes.IMFERNO.UnreferencedAsset]: 'off',
        'ST2067-21:2023/MaxCLLMaxFALL': 'off',  // one edition only
    },
});
```

## Spec selection

imferno auto-detects the CPL's Core Constraints edition and Application from the namespace and ApplicationIdentification declared in the XML. You can override this:

### CLI

```sh
# Force a specific core spec version
imferno validate ./my-package --core-spec v2020

# Force the Composition Playlist (ST 2067-3) edition
imferno validate ./my-package --cpl-spec v2016

# Force the IAB plug-in (ST 2067-201) edition
imferno validate ./my-package --iab-spec v2021

# Force an Application #2E edition
imferno validate ./my-package --app2e-spec v2023

# Disable Application #2E validation
imferno validate ./my-package --app2e-spec none
```

An `--app2e-spec` pin (or `none`) replaces the App #2E validators only;
the IAB (ST 2067-201) and ISXD (ST 2067-202) plug-in rules still run for CPLs
with IAB or ISXD Sequences. The edition pins narrow each other through their
dated references: `--cpl-spec v2016` also sets ST 2067-2:2016 and
ST 2067-201:2019, `--iab-spec v2021` also sets ST 2067-2:2020 and
ST 2067-3:2020, each announced as `EditionPinned`. When two pins point to
different editions of one spec, `--core-spec` wins over `--cpl-spec`, which
wins over `--iab-spec`; a pin always wins for its own spec.

### Rust

```rust
use imferno_core::validation::{CoreSpecTarget, AppSpecTarget};
use imferno_core::package::ValidationOptions;

let options = ValidationOptions {
    core_spec: Some(CoreSpecTarget::St2067_2_2020),
    app_specs: Some(vec![AppSpecTarget::St2067_21_2023]),
    ..Default::default()
};
```

**`CoreSpecTarget`**: `St2067_2_2013`, `St2067_2_2016`, `St2067_2_2020`

**`CplSpecTarget`** (`cpl_spec`): `St2067_3_2013`, `St2067_3_2016`, `St2067_3_2020`

**`IabSpecTarget`** (`iab_spec`): `St2067_201_2019`, `St2067_201_2021`, `St2067_201_2026`

**`AppSpecTarget`**: `St2067_21_2014`, `St2067_21_2016`, `St2067_21_2020`, `St2067_21_2023`, `St2067_21_2026`

### WASM

```typescript
const result = await validatePackage(files, null, {
    coreSpec: 'v2020',
    app2eSpec: 'v2023',
});
```

- `coreSpec`: `"auto"` | `"v2013"` | `"v2016"` | `"v2020"`
- `cplSpec`: `"auto"` | `"v2013"` | `"v2016"` | `"v2020"` (ST 2067-3)
- `iabSpec`: `"auto"` | `"v2019"` | `"v2021"` | `"v2026"` (ST 2067-201)
- `app2eSpec`: `"auto"` | `"none"` | `"v2014"` | `"v2016"` | `"v2020"` | `"v2023"` | `"v2026"`

### Node.js

```typescript
import { validatePackage } from '@imferno/node';

const result = validatePackage({ path: './my-imp' }, {
    coreSpec: 'v2020',
    app2eSpec: 'v2023',
});
```

- `coreSpec`: `"auto"` | `"v2013"` | `"v2016"` | `"v2020"`
- `cplSpec`: `"auto"` | `"v2013"` | `"v2016"` | `"v2020"` (ST 2067-3)
- `iabSpec`: `"auto"` | `"v2019"` | `"v2021"` | `"v2026"` (ST 2067-201)
- `app2eSpec`: `"auto"` | `"none"` | `"v2014"` | `"v2016"` | `"v2020"` | `"v2023"` | `"v2026"`

`listRules()` (Node and WASM) returns the catalogue with each rule's edition table.
See the [Rule codes](/imferno/pr-255/reference/codes.md) reference for the full catalogue.

## SARIF output

Findings can be exported as a [SARIF 2.1.0](https://docs.oasis-open.org/sarif/sarif/v2.1.0/) log for code-scanning tools:

```sh
imferno validate ./my-package --format sarif > imferno.sarif
```

```typescript
import { validatePackage, toSarif } from '@imferno/node';
const log = toSarif(validatePackage({ path: './my-imp' }));
```

Each rule is a SARIF rule (`ruleId` = `ST2067-3/SegmentDuration`); each spec
edition is a taxonomy (`ST2067-3:2016`) whose taxa are its clauses, and every
result points at the clause of the edition that was applied. Artifact URIs are
relative to the package root (`uriBaseId` `PKGROOT`, resolved in
`originalUriBaseIds`). Findings switched off by a rules config are included
with a suppression, at their original level.

## Which edition is applied

Every edition choice follows one rule: an edition pinned by an option wins;
a pinned ST 2067-2 edition (`--core-spec` / `coreSpec`) also pins the editions
it cites (ST 2067-3, ST 2067-201 for IAB, ST 377-1/377-4 for MXF), over the
documents' namespaces, unless `--cpl-spec` / `--iab-spec` pin those separately
(`--core-spec v2016` alone checks a 2013-namespace CPL against ST 2067-2:2016
and ST 2067-3:2016); otherwise the document's namespace gives the candidate editions, and evidence
in the document that only some editions' text defines narrows them. When one
edition is left it is applied; otherwise the newest is applied and an
`IMFERNO:Package/EditionAssumed` (Info) notice names the namespace seen and the
edition used, one per document (package, CPL, MXF file). When the namespace
allows only one edition but other evidence names another, the namespace's
edition is applied and `IMFERNO:Package/EditionConflict` (Warning) names both
editions and the evidence. Every edition a pin sets, directly or through a
pinned ST 2067-2 edition, is announced by `IMFERNO:Package/EditionPinned`
(Info), one per document and spec: the edition applied, the pin it comes
from, what the document declares and gives on its own (and whether that would
have been an `EditionConflict` or `EditionAssumed`), and any evidence in the
document that points elsewhere (the pin wins; no `EditionConflict`). For the
package and CPLs it is reported also when the pin agrees with the document,
so a report always shows the manual choices. For an MXF track file (one
notice for ST 377-1, ST 377-4 and ST 2067-201) it is reported only when the
pins change its editions: every ST 2067-2 edition cites the same ST 377
editions. ST 377 editions that come from an assumed ST 2067-201 edition are
not in it; the `EditionAssumed` notice below names them. A Core Constraints
namespace listed in a CPL's ApplicationIdentification is not a pin and adds no second Core Constraints
validator: it is evidence for the CPL's one Core Constraints edition (a pin
wins over it, and a contradiction is an `EditionConflict`).

- **ST 2067-2, package** (Packing List, Asset Map, ingest; `--core-spec` /
  `coreSpec`): an ST 429-8 Packing List means 2013; the `.../2067-2/2016/PKL`
  namespace is shared by 2016 and 2020, and the CPLs whose own Core
  Constraints edition is determined (below) decide.
- **ST 2067-2, CPL** (`--core-spec` / `coreSpec`): the 2013 CPL namespace means
  2013; the 2016 CPL namespace is shared by 2016 and 2020. Evidence: the
  namespace of the `ApplicationIdentification` element (else the Core
  Constraints namespaces the CPL declares), and the ST 2067-2 edition each
  listed App #2E edition references (2014 → 2013, 2016 → 2016, 2020/2023/2026
  → 2020).
- **ST 2067-3, CPL** (`--cpl-spec` / `cplSpec`): the 2013 namespace means 2013;
  2016 and 2020 share the 2016 namespace, and the only evidence is a Marker
  Label in the `2020#standard-markers` scope, which only 2020 defines. An
  ST 429-7 (D-Cinema) or unknown namespace is not an IMF Composition Playlist:
  it gets `ST2067-2/NotImfCompositionPlaylist` (Error) naming the namespace,
  and no ST 2067-3, Core Constraints or application rules.
- **ST 2067-201, CPL with IAB** (`--iab-spec` / `iabSpec`): every edition
  (2019, 2021, 2026) uses the 2019 namespace. ST 2067-201:2019 cites
  ST 2067-2:2016, 2021 and 2026 cite ST 2067-2:2020, so a determined or pinned
  Core Constraints edition names 2019, or leaves 2021 and 2026; an
  `IABMaxObjectCount` item or `IABChannelSubDescriptor` in the IAB essence
  descriptor (2026 only) names 2026. Otherwise the newest is applied and
  announced. The track files its IAB
  Virtual Tracks reference get the same edition.
- **ST 377-1 / ST 377-4, MXF track file**: MXF has no namespace; the dated
  normative references of the specs that apply to the file decide. Every
  ST 2067-2 edition references ST 377-1:2011; ST 2067-2:2020 references
  ST 377-4:2012 (2013 and 2016 cite "ST 377-4:2011", which never existed; it is read as
  ST 377-4:2012, the only edition then).
  For a track file a CPL IAB Virtual Track references, ST 2067-201 adds its
  references (2021: ST 377-1:2019; 2026: ST 377-1:2019 and ST 377-4:2021),
  also when that ST 2067-201 edition is assumed; the ST 377 editions the
  assumption changes are announced for the file in one `EditionAssumed`
  notice. For a track file an ISXD, S-ADM or ADM Virtual Track references,
  the plug-in adds ST 377-1:2019 (ST 2067-202:2023 and ST 2067-203:2023 cite
  it; ST 2067-204:2026-05 cites ST 377-1 undated, read as the edition current
  at its publication, ST 377-1:2019). When these do not leave one edition,
  the newest is applied, announced for the file only when it has findings of
  that spec. ST 2067-201 rules on a track
  file (IAB labeling) use the edition the referencing CPL's IAB plug-in
  applies; a file no CPL IAB Virtual Track references gets the newest
  (2026), announced.

ST 2067-2:2013 defines no delivery requirements, so for a 2013 package the
delivery rules of later editions are not checked and
`IMFERNO:Package/DeliveryNotChecked` is reported instead. Packing List Size
and Hash mismatches of a 2013 package are reported under ST 429-8:2007 (its
Packing List spec). ST 429-9:2007 and :2014 share the Asset Map namespace;
ST 429-9 rules are checked against 2014, and an `EditionAssumed` notice says
so when the report has ST 429-9 findings.
