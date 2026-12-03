> For AI agents: the complete documentation index is available at /imferno/pr-177/llms.txt, the full documentation bundle is available at /imferno/pr-177/llms-full.txt.

# Standards

The SMPTE standards imferno checks and the editions it validates against.
Each standard has its own page that says what imferno checks and what it
does not, followed by the list of its requirements.

A requirement is one "shall" or "shall not" sentence in the standard's
text. **Covered** means imferno checks it; **Not covered** means software
could check it from the delivered files, but imferno does not yet;
**not machine-checkable** (n/m\*) means it cannot be decided
from the files at all, so it is not counted. Coverage gives, per edition,
the requirements covered of those that can be checked. A standard marked —
has no requirement list yet; its page says what is checked. No standard is
checked completely.

How requirements are counted is under
[Requirement coverage](#requirement-coverage); the rules themselves, per
edition, are on each standard's page, and [Rule codes](/imferno/pr-177/reference/codes.md) finds a code. The
traceability matrix behind the numbers can be downloaded as
<a href="../traceability.json">JSON</a> or
<a href="../traceability.csv">CSV</a> (see [How to verify](#how-to-verify)).

| Standard                                                                                    | Editions                                                                                                                                                                                                                                                                                                                                                 | Coverage                                        |
| ------------------------------------------------------------------------------------------- | -------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------------- | ----------------------------------------------- |
| [ST 2067-2 Core Constraints](/imferno/pr-177/reference/requirements/st2067-2.md)            | [2013](/imferno/pr-177/reference/requirements/st2067-2.md#2013)<br />[2016](/imferno/pr-177/reference/requirements/st2067-2.md#2016)<br />[2020](/imferno/pr-177/reference/requirements/st2067-2.md#2020)                                                                                                                                                | 65/95<br />89/123<br />89/121                   |
| [ST 2067-3 Composition Playlist](/imferno/pr-177/reference/requirements/st2067-3.md)        | [2013](/imferno/pr-177/reference/requirements/st2067-3.md#2013)<br />[2016](/imferno/pr-177/reference/requirements/st2067-3.md#2016)<br />[2020](/imferno/pr-177/reference/requirements/st2067-3.md#2020)                                                                                                                                                | 38/49<br />40/50<br />42/51                     |
| [ST 2067-5 Essence Component](/imferno/pr-177/reference/requirements/st2067-5.md)           | [2013](/imferno/pr-177/reference/requirements/st2067-5.md#2013)<br />[2020](/imferno/pr-177/reference/requirements/st2067-5.md#2020)                                                                                                                                                                                                                     | 43/65<br />47/68                                |
| [ST 2067-9 Sidecar Composition Map](/imferno/pr-177/reference/requirements/st2067-9.md)     | [2018](/imferno/pr-177/reference/requirements/st2067-9.md#2018)                                                                                                                                                                                                                                                                                          | 13/14                                           |
| [ST 2067-20 Application #2](/imferno/pr-177/reference/requirements/st2067-20.md)            | [2013](/imferno/pr-177/reference/requirements/st2067-20.md#2013)<br />[2016](/imferno/pr-177/reference/requirements/st2067-20.md#2016)                                                                                                                                                                                                                   | 43/62<br />44/62                                |
| [ST 2067-21 Application #2E](/imferno/pr-177/reference/requirements/st2067-21.md)           | [2014](/imferno/pr-177/reference/requirements/st2067-21.md#2014)<br />[2016](/imferno/pr-177/reference/requirements/st2067-21.md#2016)<br />[2020](/imferno/pr-177/reference/requirements/st2067-21.md#2020)<br />[2023](/imferno/pr-177/reference/requirements/st2067-21.md#2023)<br />[2026](/imferno/pr-177/reference/requirements/st2067-21.md#2026) | 5/6<br />11/16<br />49/70<br />50/91<br />49/90 |
| [ST 2067-50 Application #5 ACES](/imferno/pr-177/reference/requirements/st2067-50.md)       | [2018](/imferno/pr-177/reference/requirements/st2067-50.md#2018)                                                                                                                                                                                                                                                                                         | 30/47                                           |
| [ST 2067-201 IAB](/imferno/pr-177/reference/requirements/st2067-201.md)                     | [2019](/imferno/pr-177/reference/requirements/st2067-201.md#2019)<br />[2021](/imferno/pr-177/reference/requirements/st2067-201.md#2021)<br />[2026](/imferno/pr-177/reference/requirements/st2067-201.md#2026)                                                                                                                                          | 19/37<br />18/36<br />19/41                     |
| [ST 2067-202 ISXD](/imferno/pr-177/reference/requirements/st2067-202.md)                    | [2023](/imferno/pr-177/reference/requirements/st2067-202.md#2023)                                                                                                                                                                                                                                                                                        | 14/31                                           |
| [ST 2067-203 S-ADM](/imferno/pr-177/reference/requirements/st2067-203.md)                   | [2023](/imferno/pr-177/reference/requirements/st2067-203.md#2023)                                                                                                                                                                                                                                                                                        | 31/54                                           |
| [ST 2067-204 ADM](/imferno/pr-177/reference/requirements/st2067-204.md)                     | [2026-05](/imferno/pr-177/reference/requirements/st2067-204.md#2026-05)                                                                                                                                                                                                                                                                                  | 16/39                                           |
| [ST 2067-100 Output Profile List](/imferno/pr-177/reference/requirements/st2067-100.md)     | 2014                                                                                                                                                                                                                                                                                                                                                     | —                                               |
| [ST 2067-101 OPL Image Macros](/imferno/pr-177/reference/requirements/st2067-101.md)        | 2014, 2018                                                                                                                                                                                                                                                                                                                                               | —                                               |
| [ST 2067-102 Pixel Color Schemes](/imferno/pr-177/reference/requirements/st2067-102.md)     | 2014, 2017, 2022                                                                                                                                                                                                                                                                                                                                         | —                                               |
| [ST 2067-103 OPL Audio Macros](/imferno/pr-177/reference/requirements/st2067-103.md)        | 2014, 2021                                                                                                                                                                                                                                                                                                                                               | —                                               |
| [ST 429-9 Asset Map](/imferno/pr-177/reference/requirements/st429-9.md)                     | [2014](/imferno/pr-177/reference/requirements/st429-9.md#2014)                                                                                                                                                                                                                                                                                           | 18/21                                           |
| [ST 429-8 Packing List](/imferno/pr-177/reference/requirements/st429-8.md)                  | [2007](/imferno/pr-177/reference/requirements/st429-8.md#2007)                                                                                                                                                                                                                                                                                           | 26/26                                           |
| [ST 430-2 Digital Certificate](/imferno/pr-177/reference/requirements/st430-2.md)           | 2006, 2017                                                                                                                                                                                                                                                                                                                                               | —                                               |
| [ST 429-6 Track File Encryption](/imferno/pr-177/reference/requirements/st429-6.md)         | 2006                                                                                                                                                                                                                                                                                                                                                     | —                                               |
| [ST 382 AES3 and BWF in MXF](/imferno/pr-177/reference/requirements/st382.md)               | 2007                                                                                                                                                                                                                                                                                                                                                     | —                                               |
| [ST 2067-8 Common Audio Labels](/imferno/pr-177/reference/requirements/st2067-8.md)         | 2013                                                                                                                                                                                                                                                                                                                                                     | —                                               |
| [W3C IMSC1](/imferno/pr-177/reference/requirements/w3c-imsc1.md)                            | —                                                                                                                                                                                                                                                                                                                                                        | —                                               |
| [ST 377-1 MXF File Format](/imferno/pr-177/reference/requirements/st377-1.md)               | 2011, 2019                                                                                                                                                                                                                                                                                                                                               | —                                               |
| [ST 377-4 MXF Audio Labeling](/imferno/pr-177/reference/requirements/st377-4.md)            | 2012, 2021                                                                                                                                                                                                                                                                                                                                               | —                                               |
| [ST 377-41 MXF Audio Label Vocabulary](/imferno/pr-177/reference/requirements/st377-41.md)  | —                                                                                                                                                                                                                                                                                                                                                        | —                                               |
| [ST 379-2 Constrained Generic Container](/imferno/pr-177/reference/requirements/st379-2.md) | —                                                                                                                                                                                                                                                                                                                                                        | —                                               |
| [ST 422 JPEG 2000 in MXF](/imferno/pr-177/reference/requirements/st422.md)                  | —                                                                                                                                                                                                                                                                                                                                                        | —                                               |
| [ST 2065-5 ACES in MXF](/imferno/pr-177/reference/requirements/st2065-5.md)                 | [2016](/imferno/pr-177/reference/requirements/st2065-5.md#2016)                                                                                                                                                                                                                                                                                          | 31/45                                           |

## Requirement coverage

For ST 2067-2, ST 2067-3, ST 2067-5, ST 2067-9, ST 2067-20, ST 2067-21, ST 429-8, ST 429-9, ST 2067-201, ST 2067-202, ST 2067-203, ST 2067-204, ST 2067-50 and ST 2065-5 every requirement of every
edition is listed, so the Coverage column gives a number per edition: the
"shall" requirements covered (by a rule, or by the XML schema imferno
validates against) of all the checkable ones, and how many cannot be checked
by software at all (not machine-checkable). The homepage shows the same
numbers per edition.

Each requirement has one of these statuses:

- **Covered**: a rule reports it when it is not met. **Covered (schema)**:
  the XML schema imferno validates against enforces it.
- **Not covered**: software could check it from the delivered files (if
  need be by decoding the essence or verifying a signature), but imferno
  does not yet, or only in part. A requirement covered only in part counts
  here.
- **Not machine-checkable (n/m\*)**: no validator can check it from the delivered
  files: what free text means, intent or the intended audience, or keys
  that are not delivered with the package. A requirement whose
  checkable part is checked and whose rest is of this kind counts here.
- **Not applicable**: sentences that define a term or a value, or that are
  requirements on software, processes or other specifications: nothing in
  the files to check. They are not listed on the requirement pages and not
  counted.

_Checkable_ requirements are the covered and the not covered ones. A
requirement that only says something conforms to other clauses ("an Image
Track File conforms to 5.1 and 5.2") is covered only when every requirement
of those clauses is; its status is worked out from theirs, and it still
counts once. In the same way, a requirement that makes another standard
apply ("the normative provisions of SMPTE ST 2067-20 shall apply", "all
provisions of SMPTE ST 2067-2 shall apply") is covered only when every
requirement of that standard's edition is, leaving out the clauses the
edition replaces; it counts once, and the requirements it brings in are
counted under their own standard. The Status column shows their score next
to the edition's own, as in "2014: 5 of 6 checkable covered (+ ST
2067-20:2013 via §4.1: 42 of 61)": for ST 2067-21:2014 and :2016 nearly all
requirements come from ST 2067-20 that way. The two numbers are not added:
the edition's own count holds the requirement that makes ST 2067-20 apply
once, and the second number is what stands behind it: the score of that
ST 2067-20 edition without the clauses the edition specifies otherwise
(§7.1 for 2014), so with no exceptions it is that standard's own score.
The homepage shows it on a line starting with +.

How requirements are counted:

- One requirement is one normative sentence with "shall" or "shall not" in
  a normative clause (Clause 4 onwards) or a normative annex. Notes,
  footnotes, examples and informative annexes do not count.
- A list whose items each carry their own "shall" counts one per item; a
  sentence that only introduces the list does not count.
- A table whose rows each state a constraint ("Shall be present") counts one
  per row, and its "shall be ignored" entries once; a sentence that only
  says the table applies does not count. A table of values that one
  sentence refers to counts once, with that sentence.
- "Shall conform to" another standard counts once.
- "Should" and "should not" are counted separately.
- A requirement that is covered only in part counts as not covered (or not
  machine-checkable, as above).

| Standard                                                            | Edition | Shall | Covered | Covered (schema) | Not covered | Not machine-checkable (n/m\*) | Covered of checkable | Should: covered of checkable |
| ------------------------------------------------------------------- | ------- | ----- | ------- | ---------------- | ----------- | ----------------------------- | -------------------- | ---------------------------- |
| [ST 2067-2](/imferno/pr-177/reference/requirements/st2067-2.md)     | 2013    | 105   | 64      | 1                | 30          | 10                            | 65 of 95             | 1 of 2                       |
| [ST 2067-2](/imferno/pr-177/reference/requirements/st2067-2.md)     | 2016    | 133   | 87      | 2                | 34          | 10                            | 89 of 123            | 4 of 5                       |
| [ST 2067-2](/imferno/pr-177/reference/requirements/st2067-2.md)     | 2020    | 131   | 87      | 2                | 32          | 10                            | 89 of 121            | 5 of 6                       |
| [ST 2067-3](/imferno/pr-177/reference/requirements/st2067-3.md)     | 2013    | 70    | 33      | 5                | 11          | 21                            | 38 of 49             | 0 of 1                       |
| [ST 2067-3](/imferno/pr-177/reference/requirements/st2067-3.md)     | 2016    | 71    | 35      | 5                | 10          | 21                            | 40 of 50             | 0 of 1                       |
| [ST 2067-3](/imferno/pr-177/reference/requirements/st2067-3.md)     | 2020    | 73    | 37      | 5                | 9           | 22                            | 42 of 51             | 0 of 1                       |
| [ST 2067-5](/imferno/pr-177/reference/requirements/st2067-5.md)     | 2013    | 67    | 43      | 0                | 22          | 2                             | 43 of 65             | 5 of 5                       |
| [ST 2067-5](/imferno/pr-177/reference/requirements/st2067-5.md)     | 2020    | 70    | 47      | 0                | 21          | 2                             | 47 of 68             | 5 of 5                       |
| [ST 2067-9](/imferno/pr-177/reference/requirements/st2067-9.md)     | 2018    | 19    | 11      | 2                | 1           | 5                             | 13 of 14             | 0 of 0                       |
| [ST 2067-20](/imferno/pr-177/reference/requirements/st2067-20.md)   | 2013    | 68    | 43      | 0                | 19          | 6                             | 43 of 62             | 0 of 0                       |
| [ST 2067-20](/imferno/pr-177/reference/requirements/st2067-20.md)   | 2016    | 68    | 44      | 0                | 18          | 6                             | 44 of 62             | 0 of 0                       |
| [ST 2067-21](/imferno/pr-177/reference/requirements/st2067-21.md)   | 2014    | 6     | 5       | 0                | 1           | 0                             | 5 of 6               | 0 of 0                       |
| [ST 2067-21](/imferno/pr-177/reference/requirements/st2067-21.md)   | 2016    | 21    | 10      | 1                | 5           | 5                             | 11 of 16             | 1 of 1                       |
| [ST 2067-21](/imferno/pr-177/reference/requirements/st2067-21.md)   | 2020    | 81    | 48      | 1                | 21          | 11                            | 49 of 70             | 1 of 1                       |
| [ST 2067-21](/imferno/pr-177/reference/requirements/st2067-21.md)   | 2023    | 102   | 49      | 1                | 41          | 11                            | 50 of 91             | 2 of 2                       |
| [ST 2067-21](/imferno/pr-177/reference/requirements/st2067-21.md)   | 2026    | 101   | 48      | 1                | 41          | 11                            | 49 of 90             | 2 of 3                       |
| [ST 429-8](/imferno/pr-177/reference/requirements/st429-8.md)       | 2007    | 30    | 19      | 7                | 0           | 4                             | 26 of 26             | 0 of 0                       |
| [ST 429-9](/imferno/pr-177/reference/requirements/st429-9.md)       | 2014    | 21    | 18      | 0                | 3           | 0                             | 18 of 21             | 1 of 1                       |
| [ST 2067-201](/imferno/pr-177/reference/requirements/st2067-201.md) | 2019    | 40    | 19      | 0                | 18          | 3                             | 19 of 37             | 6 of 6                       |
| [ST 2067-201](/imferno/pr-177/reference/requirements/st2067-201.md) | 2021    | 39    | 18      | 0                | 18          | 3                             | 18 of 36             | 6 of 6                       |
| [ST 2067-201](/imferno/pr-177/reference/requirements/st2067-201.md) | 2026    | 44    | 19      | 0                | 22          | 3                             | 19 of 41             | 6 of 8                       |
| [ST 2067-202](/imferno/pr-177/reference/requirements/st2067-202.md) | 2023    | 31    | 14      | 0                | 17          | 0                             | 14 of 31             | 0 of 0                       |
| [ST 2067-203](/imferno/pr-177/reference/requirements/st2067-203.md) | 2023    | 56    | 31      | 0                | 23          | 2                             | 31 of 54             | 6 of 8                       |
| [ST 2067-204](/imferno/pr-177/reference/requirements/st2067-204.md) | 2026-05 | 41    | 16      | 0                | 23          | 2                             | 16 of 39             | 0 of 6                       |
| [ST 2067-50](/imferno/pr-177/reference/requirements/st2067-50.md)   | 2018    | 54    | 30      | 0                | 17          | 7                             | 30 of 47             | 0 of 0                       |
| [ST 2065-5](/imferno/pr-177/reference/requirements/st2065-5.md)     | 2016    | 45    | 31      | 0                | 14          | 0                             | 31 of 45             | 0 of 0                       |

## How to verify

Each number on these pages can be traced and rerun. The traceability matrix
lists, for every requirement of every edition (the not-applicable ones
included), the chain standard → edition → clause → requirement → rules →
tests, with a link to the edition on pub.smpte.org:
<a href="../traceability.json">traceability.json</a> and
<a href="../traceability.csv">traceability.csv</a>. The requirement pages
give the number of tests per requirement and list the tests once per rule.

What is measured, and what is not:

- **Tests** are the test functions of the workspace (1712 found). The
  scan in `xtask/src/test_scan.rs` reads their source; it does not run
  them. A test refers to a rule by its id or code in a string, by its
  name in a string passed to an assertion or filter call, by a path to
  the rule in the catalogue, or in a `covers:` comment. A `covers:`
  comment only counts in a test that contains an assertion.
- **Positive or negative.** The scan reads the statement around each
  reference. A test that asserts the rule is reported is a positive
  test; one that asserts it is not reported (`!has(..)`, `.is_empty()`,
  `== 0`, a list of codes that must not occur) is a negative test. A
  reference that switches a rule off or builds a finding from it counts
  as neither. Only a positive test makes a rule tested.
- **Helpers.** A reference inside a helper function counts for the tests
  that call that helper, and takes the sense of the call: a helper
  called inside `assert!(!..)` gives a negative test.
- **Rules** are the checks in the rule catalogue: 679 in all. 628
  have at least one positive test. The other 51 are listed in
  `xtask/known-untested.txt`, which may only shrink. A rule whose tests
  are all negative counts as untested (0 such rules now).
- **Requirements**: of the 955 requirements checked by rules,
  827 have a positive test for each of their rules. A test
  that names a rule without an edition counts for every edition of that
  rule. In 359 of them each rule's test names the edition:
  the rule's code in that edition, or its id when the rule exists in one
  edition only.

To reproduce:

```sh
cargo xtask generate-docs   # regenerates these pages and the matrix
cargo test                  # runs the tests the matrix names
cargo test -p xtask         # fails if a test names a rule that does not
                            # exist, or a rule without a test is not listed
```

A standard not in this table is not checked. A CPL of an Application
without a validator in imferno (for example Application #3, ST 2067-30,
or Application #4, ST 2067-40) is checked against the core constraints
only, and the report says that its Application was not validated.

## Test corpus

Tests run against a vendored IMF corpus covering: Application #2,
Application #2E (2020 and 2023 namespaces), Application #5 (ACES), IAB,
ISXD, JPEG 2000 High Throughput, timed text, OPL, SCM and the MERIDIAN
sample.

The ST 2067-203 (S-ADM) and ST 2067-204 (ADM) Track File rules are also
run against the Fraunhofer SMPTE working-group test corpus (10 MXF files,
CC BY-NC-ND 4.0, not vendored). Fetch it with
`scripts/fetch-fraunhofer-corpus.sh` and run the checks with
`cargo run --example fraunhofer_corpus_check -- test-data/Fraunhofer-SMPTE-ST2067-203-204`.
