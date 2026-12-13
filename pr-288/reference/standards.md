> For AI agents: the complete documentation index is available at /imferno/pr-288/llms.txt, the full documentation bundle is available at /imferno/pr-288/llms-full.txt.

# Standards

The SMPTE standards imferno checks and the editions it validates against.
Every requirement of every edition is listed on the standard's page.[^lists]
Shall requirements are errors when broken, should requirements are warnings.
Covered counts the requirements imferno checks, out of those software can
check; "partly" counts those it checks only in part, which are not counted
as covered. n/m\* counts those no software can check from the files.

-  Covered
-  Partly covered
-  Not covered
-  Not machine-checkable (n/m*)



| Standard | Editions | Shall (covered / checkable) | Should (covered / checkable) | Not checkable (n/m*) |
| --- | --- | --- | --- | --- |
| IMF (ST 2067) |
| [ST 2067-2 Core Constraints](/imferno/pr-288/reference/requirements/st2067-2) | [2013](/imferno/pr-288/reference/requirements/st2067-2#2013) | 69 + 12 partly / 87+ ST 2067-5:2013 42 / 64+ ST 377-4:2012 2 / 24+ ST 429-5:2009 11 / 42+ ST 2052-1:2010 5 / 15+ ST 436-1:2013 18 / 44 | 1 + 1 partly / 2 | 19 |
| [2016](/imferno/pr-288/reference/requirements/st2067-2#2016) | 94 + 14 partly / 114+ ST 2067-5:2013 42 / 64+ ST 377-4:2012 2 / 24+ ST 429-5:2009 11 / 42+ IMSC1:1.0 27 / 86+ IMSC1:1.0 27 / 86+ ST 436-1:2013 18 / 44+ ST 429-8:2007 24 / 24 | 4 + 1 partly / 5 | 21 |
| [2020](/imferno/pr-288/reference/requirements/st2067-2#2020) | 93 + 15 partly / 112+ ST 2067-5:2020 45 / 68+ ST 377-4:2012 2 / 24+ ST 429-5:2017 9 / 33+ IMSC1:1.1 17 / 117+ ST 436-1:2013 18 / 44+ ST 429-8:2007 24 / 24 | 5 + 1 partly / 6 | 20 |
| [ST 2067-3 Composition Playlist](/imferno/pr-288/reference/requirements/st2067-3) | [2013](/imferno/pr-288/reference/requirements/st2067-3#2013) | 38 + 7 partly / 49 | 0 / 1 | 21 |
| [2016](/imferno/pr-288/reference/requirements/st2067-3#2016) | 40 + 7 partly / 50 | 0 / 1 | 21 |
| [2020](/imferno/pr-288/reference/requirements/st2067-3#2020) | 42 + 6 partly / 51 | 0 / 1 | 22 |
| [ST 2067-5 Essence Component](/imferno/pr-288/reference/requirements/st2067-5) | [2013](/imferno/pr-288/reference/requirements/st2067-5#2013) | 42 + 16 partly / 64 | 5 + 1 partly / 6 | 3 |
| [2020](/imferno/pr-288/reference/requirements/st2067-5#2020) | 45 + 18 partly / 68 | 5 / 5 | 3 |
| [ST 2067-9 Sidecar Composition Map](/imferno/pr-288/reference/requirements/st2067-9) | [2018](/imferno/pr-288/reference/requirements/st2067-9#2018) | 14 / 14 | — | 7 |
| [ST 2067-20 Application #2](/imferno/pr-288/reference/requirements/st2067-20) | [2013](/imferno/pr-288/reference/requirements/st2067-20#2013) | 51 + 6 partly / 63+ ST 2067-2:2013 69 / 87 | — | 6 |
| [2016](/imferno/pr-288/reference/requirements/st2067-20#2016) | 52 + 6 partly / 63+ ST 2067-2:2016 94 / 114 | — | 6 |
| [ST 2067-21 Application #2E](/imferno/pr-288/reference/requirements/st2067-21) | [2014](/imferno/pr-288/reference/requirements/st2067-21#2014) | 5 / 6+ ST 2067-20:2013 50 / 62 | — | 0 |
| [2016](/imferno/pr-288/reference/requirements/st2067-21#2016) | 12 + 1 partly / 17+ ST 2067-20:2016 50 / 60 | 1 / 1 | 6 |
| [2020](/imferno/pr-288/reference/requirements/st2067-21#2020) | 60 + 3 partly / 67+ ST 2067-2:2020 93 / 112 | 1 / 1 | 15 |
| [2023](/imferno/pr-288/reference/requirements/st2067-21#2023) | 78 + 6 partly / 88+ ST 2067-2:2020 93 / 112 | 2 / 2 | 15 |
| [2026](/imferno/pr-288/reference/requirements/st2067-21#2026) | 77 + 6 partly / 87+ ST 2067-2:2020 93 / 112 | 3 / 3 | 15 |
| [ST 2067-50 Application #5 ACES](/imferno/pr-288/reference/requirements/st2067-50) | [2018](/imferno/pr-288/reference/requirements/st2067-50#2018) | 30 + 6 partly / 47+ ST 2067-2:2016 94 / 114+ ST 2065-5:2016 31 / 45 | — | 7 |
| [ST 2067-201 IAB](/imferno/pr-288/reference/requirements/st2067-201) | [2019](/imferno/pr-288/reference/requirements/st2067-201#2019) | 36 + 1 partly / 37 | 6 / 6 | 3 |
| [2021](/imferno/pr-288/reference/requirements/st2067-201#2021) | 35 + 1 partly / 36 | 6 / 6 | 3 |
| [2026](/imferno/pr-288/reference/requirements/st2067-201#2026) | 40 + 1 partly / 41 | 8 / 8 | 3 |
| [ST 2067-202 ISXD](/imferno/pr-288/reference/requirements/st2067-202) | [2023](/imferno/pr-288/reference/requirements/st2067-202#2023) | 14 + 7 partly / 31 | — | 0 |
| [ST 2067-203 S-ADM](/imferno/pr-288/reference/requirements/st2067-203) | [2023](/imferno/pr-288/reference/requirements/st2067-203#2023) | 31 + 11 partly / 54 | 6 + 1 partly / 8 | 2 |
| [ST 2067-204 ADM](/imferno/pr-288/reference/requirements/st2067-204) | [2026-05](/imferno/pr-288/reference/requirements/st2067-204#2026-05) | 16 + 4 partly / 39 | 0 / 6 | 2 |
| [ST 2067-100 Output Profile List](/imferno/pr-288/reference/requirements/st2067-100) | [2014](/imferno/pr-288/reference/requirements/st2067-100#2014) | 10 + 5 partly / 24 | — | 9 |
| [ST 2067-101 OPL Image Macros](/imferno/pr-288/reference/requirements/st2067-101) | [2014](/imferno/pr-288/reference/requirements/st2067-101#2014) | 0 + 9 partly / 9 | — | 10 |
| [2018](/imferno/pr-288/reference/requirements/st2067-101#2018) | 0 + 9 partly / 9 | — | 10 |
| [ST 2067-102 Pixel Color Schemes](/imferno/pr-288/reference/requirements/st2067-102) | [2014](/imferno/pr-288/reference/requirements/st2067-102#2014) | 0 + 2 partly / 2 | — | 4 |
| [2017](/imferno/pr-288/reference/requirements/st2067-102#2017) | 0 + 4 partly / 4 | — | 28 |
| [2022](/imferno/pr-288/reference/requirements/st2067-102#2022) | 0 + 4 partly / 4 | 2 / 2 | 49 |
| [ST 2067-103 OPL Audio Macros](/imferno/pr-288/reference/requirements/st2067-103) | [2014](/imferno/pr-288/reference/requirements/st2067-103#2014) | 3 + 5 partly / 9 | — | 1 |
| [2021](/imferno/pr-288/reference/requirements/st2067-103#2021) | 3 + 5 partly / 9 | — | 1 |
| Packaging from D-Cinema |
| [ST 429-8 Packing List](/imferno/pr-288/reference/requirements/st429-8) | [2007](/imferno/pr-288/reference/requirements/st429-8#2007) | 26 / 26 | — | 4 |
| [ST 429-9 Asset Map](/imferno/pr-288/reference/requirements/st429-9) | [2014](/imferno/pr-288/reference/requirements/st429-9#2014) | 18 + 2 partly / 21 | 1 / 1 | 0 |
| [ST 429-6 Track File Encryption](/imferno/pr-288/reference/requirements/st429-6) | [2006](/imferno/pr-288/reference/requirements/st429-6#2006) | 3 + 21 partly / 38 | 1 / 2 | 0 |
| [ST 429-5 Timed Text Track File](/imferno/pr-288/reference/requirements/st429-5) | [2009](/imferno/pr-288/reference/requirements/st429-5#2009) | 11 + 19 partly / 42 | — | 0 |
| [2017](/imferno/pr-288/reference/requirements/st429-5#2017) | 9 + 16 partly / 45 | 0 / 1 | 0 |
| [ST 430-2 Digital Certificate](/imferno/pr-288/reference/requirements/st430-2) | [2006](/imferno/pr-288/reference/requirements/st430-2#2006) | 26 / 29 | — | 10 |
| [2017](/imferno/pr-288/reference/requirements/st430-2#2017) | 26 / 29 | — | 10 |
| [ST 433 XML Data Types](/imferno/pr-288/reference/requirements/st433) | 2008, 2008-Am1 | Partial |
| MXF and essence |
| [ST 377-1 MXF File Format](/imferno/pr-288/reference/requirements/st377-1) | [2011](/imferno/pr-288/reference/requirements/st377-1#2011) | 10 + 198 partly / 500 | 0 + 17 partly / 38 | 42 |
| [2011-Am1-Am2](/imferno/pr-288/reference/requirements/st377-1#2011-Am1-Am2) | 10 + 196 partly / 513 | 0 + 17 partly / 41 | 44 |
| [2019](/imferno/pr-288/reference/requirements/st377-1#2019) | 10 + 196 partly / 513 | 0 + 17 partly / 41 | 44 |
| [ST 378 Operational Pattern 1a](/imferno/pr-288/reference/requirements/st378) | 2004 | Partial |
| [ST 379-2 Constrained Generic Container](/imferno/pr-288/reference/requirements/st379-2) | 2010 | Partial |
| [ST 377-4 MXF Audio Labeling](/imferno/pr-288/reference/requirements/st377-4) | [2012](/imferno/pr-288/reference/requirements/st377-4#2012) | 2 + 12 partly / 24 | 0 + 1 partly / 2 | 18 |
| [2021](/imferno/pr-288/reference/requirements/st377-4#2021) | 2 + 21 partly / 31 | 0 + 1 partly / 5 | 18 |
| [ST 377-41 MXF Audio Label Vocabulary](/imferno/pr-288/reference/requirements/st377-41) | 2023 | Partial |
| [ST 2067-8 Common Audio Labels](/imferno/pr-288/reference/requirements/st2067-8) | [2013](/imferno/pr-288/reference/requirements/st2067-8#2013) | 0 + 3 partly / 3 | — | 0 |
| [ST 422 JPEG 2000 in MXF](/imferno/pr-288/reference/requirements/st422) | 2013, 2014, 2019 | Partial |
| [ISO/IEC 15444-1 JPEG 2000 Core Coding](/imferno/pr-288/reference/requirements/iso-iec-15444-1) | 2004-Amd3, 2004-Amd7, 2016, 2019 | Partial |
| [ST 2065-5 ACES in MXF](/imferno/pr-288/reference/requirements/st2065-5) | [2016](/imferno/pr-288/reference/requirements/st2065-5#2016) | 31 + 5 partly / 45 | — | 0 |
| [ST 382 AES3 and BWF in MXF](/imferno/pr-288/reference/requirements/st382) | [2007](/imferno/pr-288/reference/requirements/st382#2007) | 0 + 7 partly / 30 | 1 + 2 partly / 11 | 19 |
| [2007-Am1-Am2](/imferno/pr-288/reference/requirements/st382#2007-Am1-Am2) | 0 + 7 partly / 31 | 1 + 2 partly / 11 | 17 |
| [2023](/imferno/pr-288/reference/requirements/st382#2023) | 0 / 31 | 0 / 11 | 17 |
| [ST 2098-2 Immersive Audio Bitstream](/imferno/pr-288/reference/requirements/st2098-2) | 2019, 2022 | Partial |
| [ST 2127-1 MGA in MXF](/imferno/pr-288/reference/requirements/st2127-1) | 2022 | Partial |
| [ST 2127-10 MGA with S-ADM in MXF](/imferno/pr-288/reference/requirements/st2127-10) | 2022 | Partial |
| [ST 2131 ADM in MXF](/imferno/pr-288/reference/requirements/st2131) | 2026-05 | Partial |
| [ST 436-1 VI Lines and Ancillary Data in MXF](/imferno/pr-288/reference/requirements/st436-1) | [2013](/imferno/pr-288/reference/requirements/st436-1#2013) | 18 + 8 partly / 44 | 0 / 4 | 14 |
| [ST 334-1 Caption Data in VANC](/imferno/pr-288/reference/requirements/st334-1) | 2007, 2015 | Partial |
| [ST 2001-1 RegXML](/imferno/pr-288/reference/requirements/st2001-1) | 2013, 2015 | Partial |
| [ST 2052-1 SMPTE-TT](/imferno/pr-288/reference/requirements/st2052-1) | [2010](/imferno/pr-288/reference/requirements/st2052-1#2010) | 5 + 9 partly / 15 | 0 / 1 | 12 |
| [W3C IMSC1](/imferno/pr-288/reference/requirements/w3c-imsc1) | [1.0](/imferno/pr-288/reference/requirements/w3c-imsc1#1.0) | 27 + 58 partly / 86 | 2 + 9 partly / 13 | 2 |
| [1.1](/imferno/pr-288/reference/requirements/w3c-imsc1#1.1) | 17 + 98 partly / 117 | 0 + 7 partly / 8 | 4 |
| [ST 12-1 Time and Control Code](/imferno/pr-288/reference/requirements/st12-1) | 2008, 2014 | Partial |
| Referenced but not checked yet |
| [ST 379-1 Generic Container](/imferno/pr-288/reference/requirements/st379-1) |
| [ST 410 Generic Stream Partition](/imferno/pr-288/reference/requirements/st410) |
| [ST 377-42 MCA Label Vocabulary](/imferno/pr-288/reference/requirements/st377-42) |
| [RP 2057 Text-Based Metadata in MXF](/imferno/pr-288/reference/requirements/rp-2057) |



A standard not in this table is not checked. A CPL of an Application
without a validator in imferno (for example Application #3, ST 2067-30,
or Application #4, ST 2067-40) is checked against the core constraints
only, and the report says that its Application was not validated.

[^lists]: For the standards with a requirement list. A requirement is one
    "shall" or "should" sentence in the standard's text. **Covered** means
    imferno checks it, by a rule or by the XML schema it validates against;
    **Not covered** means software could check it from the delivered files,
    but imferno does not yet; **not machine-checkable** (n/m\*) means it
    cannot be decided from the files at all, so it is not counted as
    checkable. A standard shown as Partial or Not checked instead of numbers
    has no requirement list yet; its page says what is checked. No standard is checked completely. How requirements are
    counted is under [Requirement coverage](#requirement-coverage); the rules
    themselves, per edition, are on each standard's page, and
    [Rule codes](/imferno/pr-288/reference/codes.md) finds a code. The traceability matrix
    behind the numbers can be downloaded as
    [JSON](../traceability.json) or
    [CSV](../traceability.csv) (see [How to verify](#how-to-verify)).

## Requirement coverage

For ST 2067-2, ST 2067-3, ST 2067-5, ST 2067-9, ST 2067-20, ST 2067-21, ST 429-8, ST 429-9, ST 2067-201, ST 2067-202, ST 2067-203, ST 2067-204, ST 2067-50, ST 2065-5, ST 2067-100, ST 2067-101, ST 2067-102, ST 2067-103, ST 2067-8, ST 382, ST 377-4, ST 429-6, ST 430-2, W3C IMSC1, ST 377-1, ST 429-5, ST 436-1 and ST 2052-1 every requirement of every
edition is listed, so the table gives numbers per edition: the
"shall" requirements covered (by a rule, or by the XML schema imferno
validates against) of all the checkable ones, the same for the "should"
requirements, and how many cannot be checked by software at all (not
machine-checkable). The homepage shows the same numbers per edition.

Each requirement has one of these statuses:

- **Covered**: a rule reports it when it is not met. **Covered (schema)**:
  the XML schema imferno validates against enforces it.
- **Not covered**: software could check it from the delivered files (if
  need be by decoding the essence or verifying a signature), but imferno
  does not yet, or only in part. A requirement covered only in part counts
  here; the table shows how many of them as "partly".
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
The tables show it on a line starting with +.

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

| Standard | Edition | Shall | Covered | Covered (schema) | Not covered | Not machine-checkable (n/m*) | Covered of checkable | Should: covered of checkable |
| --- | --- | --- | --- | --- | --- | --- | --- | --- |
| [ST 2067-2](/imferno/pr-288/reference/requirements/st2067-2) | 2013 | 104 | 68 | 1 | 18 | 17 | 69 of 87 | 1 of 2 |
| [ST 2067-2](/imferno/pr-288/reference/requirements/st2067-2) | 2016 | 132 | 92 | 2 | 20 | 18 | 94 of 114 | 4 of 5 |
| [ST 2067-2](/imferno/pr-288/reference/requirements/st2067-2) | 2020 | 130 | 91 | 2 | 19 | 18 | 93 of 112 | 5 of 6 |
| [ST 2067-3](/imferno/pr-288/reference/requirements/st2067-3) | 2013 | 70 | 33 | 5 | 11 | 21 | 38 of 49 | 0 of 1 |
| [ST 2067-3](/imferno/pr-288/reference/requirements/st2067-3) | 2016 | 71 | 35 | 5 | 10 | 21 | 40 of 50 | 0 of 1 |
| [ST 2067-3](/imferno/pr-288/reference/requirements/st2067-3) | 2020 | 73 | 37 | 5 | 9 | 22 | 42 of 51 | 0 of 1 |
| [ST 2067-5](/imferno/pr-288/reference/requirements/st2067-5) | 2013 | 66 | 42 | 0 | 22 | 2 | 42 of 64 | 5 of 6 |
| [ST 2067-5](/imferno/pr-288/reference/requirements/st2067-5) | 2020 | 70 | 45 | 0 | 23 | 2 | 45 of 68 | 5 of 5 |
| [ST 2067-9](/imferno/pr-288/reference/requirements/st2067-9) | 2018 | 19 | 12 | 2 | 0 | 5 | 14 of 14 | 0 of 0 |
| [ST 2067-20](/imferno/pr-288/reference/requirements/st2067-20) | 2013 | 69 | 51 | 0 | 12 | 6 | 51 of 63 | 0 of 0 |
| [ST 2067-20](/imferno/pr-288/reference/requirements/st2067-20) | 2016 | 69 | 52 | 0 | 11 | 6 | 52 of 63 | 0 of 0 |
| [ST 2067-21](/imferno/pr-288/reference/requirements/st2067-21) | 2014 | 6 | 5 | 0 | 1 | 0 | 5 of 6 | 0 of 0 |
| [ST 2067-21](/imferno/pr-288/reference/requirements/st2067-21) | 2016 | 22 | 11 | 1 | 5 | 5 | 12 of 17 | 1 of 1 |
| [ST 2067-21](/imferno/pr-288/reference/requirements/st2067-21) | 2020 | 81 | 59 | 1 | 7 | 14 | 60 of 67 | 1 of 1 |
| [ST 2067-21](/imferno/pr-288/reference/requirements/st2067-21) | 2023 | 102 | 77 | 1 | 10 | 14 | 78 of 88 | 2 of 2 |
| [ST 2067-21](/imferno/pr-288/reference/requirements/st2067-21) | 2026 | 101 | 76 | 1 | 10 | 14 | 77 of 87 | 3 of 3 |
| [ST 429-8](/imferno/pr-288/reference/requirements/st429-8) | 2007 | 30 | 19 | 7 | 0 | 4 | 26 of 26 | 0 of 0 |
| [ST 429-9](/imferno/pr-288/reference/requirements/st429-9) | 2014 | 21 | 18 | 0 | 3 | 0 | 18 of 21 | 1 of 1 |
| [ST 2067-201](/imferno/pr-288/reference/requirements/st2067-201) | 2019 | 40 | 36 | 0 | 1 | 3 | 36 of 37 | 6 of 6 |
| [ST 2067-201](/imferno/pr-288/reference/requirements/st2067-201) | 2021 | 39 | 35 | 0 | 1 | 3 | 35 of 36 | 6 of 6 |
| [ST 2067-201](/imferno/pr-288/reference/requirements/st2067-201) | 2026 | 44 | 40 | 0 | 1 | 3 | 40 of 41 | 8 of 8 |
| [ST 2067-202](/imferno/pr-288/reference/requirements/st2067-202) | 2023 | 31 | 14 | 0 | 17 | 0 | 14 of 31 | 0 of 0 |
| [ST 2067-203](/imferno/pr-288/reference/requirements/st2067-203) | 2023 | 56 | 31 | 0 | 23 | 2 | 31 of 54 | 6 of 8 |
| [ST 2067-204](/imferno/pr-288/reference/requirements/st2067-204) | 2026-05 | 41 | 16 | 0 | 23 | 2 | 16 of 39 | 0 of 6 |
| [ST 2067-50](/imferno/pr-288/reference/requirements/st2067-50) | 2018 | 54 | 30 | 0 | 17 | 7 | 30 of 47 | 0 of 0 |
| [ST 2065-5](/imferno/pr-288/reference/requirements/st2065-5) | 2016 | 45 | 31 | 0 | 14 | 0 | 31 of 45 | 0 of 0 |
| [ST 2067-100](/imferno/pr-288/reference/requirements/st2067-100) | 2014 | 33 | 6 | 4 | 14 | 9 | 10 of 24 | 0 of 0 |
| [ST 2067-101](/imferno/pr-288/reference/requirements/st2067-101) | 2014 | 19 | 0 | 0 | 9 | 10 | 0 of 9 | 0 of 0 |
| [ST 2067-101](/imferno/pr-288/reference/requirements/st2067-101) | 2018 | 19 | 0 | 0 | 9 | 10 | 0 of 9 | 0 of 0 |
| [ST 2067-102](/imferno/pr-288/reference/requirements/st2067-102) | 2014 | 6 | 0 | 0 | 2 | 4 | 0 of 2 | 0 of 0 |
| [ST 2067-102](/imferno/pr-288/reference/requirements/st2067-102) | 2017 | 32 | 0 | 0 | 4 | 28 | 0 of 4 | 0 of 0 |
| [ST 2067-102](/imferno/pr-288/reference/requirements/st2067-102) | 2022 | 53 | 0 | 0 | 4 | 49 | 0 of 4 | 2 of 2 |
| [ST 2067-103](/imferno/pr-288/reference/requirements/st2067-103) | 2014 | 10 | 3 | 0 | 6 | 1 | 3 of 9 | 0 of 0 |
| [ST 2067-103](/imferno/pr-288/reference/requirements/st2067-103) | 2021 | 10 | 3 | 0 | 6 | 1 | 3 of 9 | 0 of 0 |
| [ST 2067-8](/imferno/pr-288/reference/requirements/st2067-8) | 2013 | 3 | 0 | 0 | 3 | 0 | 0 of 3 | 0 of 0 |
| [ST 382](/imferno/pr-288/reference/requirements/st382) | 2007 | 45 | 0 | 0 | 30 | 15 | 0 of 30 | 1 of 11 |
| [ST 382](/imferno/pr-288/reference/requirements/st382) | 2007-Am1-Am2 | 44 | 0 | 0 | 31 | 13 | 0 of 31 | 1 of 11 |
| [ST 382](/imferno/pr-288/reference/requirements/st382) | 2023 | 44 | 0 | 0 | 31 | 13 | 0 of 31 | 0 of 11 |
| [ST 377-4](/imferno/pr-288/reference/requirements/st377-4) | 2012 | 40 | 2 | 0 | 22 | 16 | 2 of 24 | 0 of 2 |
| [ST 377-4](/imferno/pr-288/reference/requirements/st377-4) | 2021 | 46 | 2 | 0 | 29 | 15 | 2 of 31 | 0 of 5 |
| [ST 429-6](/imferno/pr-288/reference/requirements/st429-6) | 2006 | 38 | 3 | 0 | 35 | 0 | 3 of 38 | 1 of 2 |
| [ST 430-2](/imferno/pr-288/reference/requirements/st430-2) | 2006 | 36 | 26 | 0 | 3 | 7 | 26 of 29 | 0 of 0 |
| [ST 430-2](/imferno/pr-288/reference/requirements/st430-2) | 2017 | 36 | 26 | 0 | 3 | 7 | 26 of 29 | 0 of 0 |
| [W3C IMSC1](/imferno/pr-288/reference/requirements/w3c-imsc1) | 1.0 | 86 | 27 | 0 | 59 | 0 | 27 of 86 | 2 of 13 |
| [W3C IMSC1](/imferno/pr-288/reference/requirements/w3c-imsc1) | 1.1 | 117 | 17 | 0 | 100 | 0 | 17 of 117 | 0 of 8 |
| [ST 377-1](/imferno/pr-288/reference/requirements/st377-1) | 2011 | 533 | 10 | 0 | 490 | 33 | 10 of 500 | 0 of 38 |
| [ST 377-1](/imferno/pr-288/reference/requirements/st377-1) | 2011-Am1-Am2 | 548 | 10 | 0 | 503 | 35 | 10 of 513 | 0 of 41 |
| [ST 377-1](/imferno/pr-288/reference/requirements/st377-1) | 2019 | 548 | 10 | 0 | 503 | 35 | 10 of 513 | 0 of 41 |
| [ST 429-5](/imferno/pr-288/reference/requirements/st429-5) | 2009 | 42 | 11 | 0 | 31 | 0 | 11 of 42 | 0 of 0 |
| [ST 429-5](/imferno/pr-288/reference/requirements/st429-5) | 2017 | 45 | 9 | 0 | 36 | 0 | 9 of 45 | 0 of 1 |
| [ST 436-1](/imferno/pr-288/reference/requirements/st436-1) | 2013 | 58 | 18 | 0 | 26 | 14 | 18 of 44 | 0 of 4 |
| [ST 2052-1](/imferno/pr-288/reference/requirements/st2052-1) | 2010 | 27 | 5 | 0 | 10 | 12 | 5 of 15 | 0 of 1 |



## How to verify

Each number on these pages can be traced and rerun. The traceability matrix
lists, for every requirement of every edition (the not-applicable ones
included), the chain standard → edition → clause → requirement → rules →
tests, with a link to the edition on pub.smpte.org:
[traceability.json](../traceability.json) and
[traceability.csv](../traceability.csv). The requirement pages
give the number of tests per requirement and list the tests once per rule.

What is measured, and what is not:

- **Tests** are the test functions of the workspace (2341 found). The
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
- **Rules** are the checks in the rule catalogue: 947 in all. 898
  have at least one positive test. The other 49 are listed in
  `xtask/known-untested.txt`, which may only shrink. A rule whose tests
  are all negative counts as untested (0 such rules now).
- **Requirements**: of the 1303 requirements checked by rules,
  1169 have a positive test for each of their rules. A test
  that names a rule without an edition counts for every edition of that
  rule. In 621 of them each rule's test names the edition:
  the rule's code in that edition, or its id when the rule exists in one
  edition only.

To reproduce:

```sh
cargo xtask generate-docs   # regenerates the data of these pages and the matrix
cargo test                  # runs the tests the matrix names
cargo test -p xtask         # fails if a test names a rule that does not
                            # exist, or a rule without a test is not listed
```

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
