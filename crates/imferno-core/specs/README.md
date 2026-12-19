# SMPTE XML schemas

The XML Schema (XSD) documents imferno validates against at run time
(`src/xsd/`), compiled in with `include_str!`. Each is the document element
SMPTE publishes with its standard, byte for byte, unless the table says
otherwise.

## Where they come from

pub.smpte.org publishes every SMPTE document. For a version of a standard,
`https://pub.smpte.org/doc/<doc>/<yyyymmdd>-pub/` links a zip,
`<doc>-<yyyymmdd>-pub.zip`, that holds the standard and, for most, a second
zip with its document elements (the XSDs) and a readme. The table names the
outer zip, the path inside it, and the SHA-256 of the vendored file.

| File | Standard | Outer zip → inner path | SHA-256 |
|---|---|---|---|
| `imf-core-constraints-20130620.xsd` | ST 2067-2:2013 Core Constraints | `st2067-2/20130829-pub/st2067-2-20130829-pub.zip` → `st2067-2-2013.zip` → `imf-core-constraints-20130620.xsd` | `5e87522b8ac7de5bb35917843ad0c90cb20e4b8ae611020f8f5c494dbccf1764` |
| `st2067-2a-2016.xsd` | ST 2067-2:2016 Core Constraints | `st2067-2/20160518-pub/st2067-2-20160518-pub.zip` → `st2067-2-2016.zip` → `st2067-2a-2016.xsd` | `c3e9258ccd2302f0b43ce8b42c052c11bea967dc7fd6a49fc46e5ecda498f8b0` |
| `st2067-2b-2016.xsd` | ST 2067-2:2016 Annex K Packing List | `st2067-2/20160518-pub/st2067-2-20160518-pub.zip` → `st2067-2-2016.zip` → `st2067-2b-2016.xsd` | `ae572babd740b1f0a71bf5314a9587cea424e3a69b4b620516c28575b62f6778` |
| `st2067-2a-2020.xsd` | ST 2067-2:2020 Core Constraints | `st2067-2/20200407-pub/st2067-2-20200407-pub.zip` → `st2067-2-2020.zip` → `st2067-2a-2020.xsd` | `bd6fe6f245f5649b75e0562c522b498f7029b4c9561a4c751356813773242bf0` |
| `st2067-2b-2020.xsd` | ST 2067-2:2020 Annex J Packing List | `st2067-2/20200407-pub/st2067-2-20200407-pub.zip` → `st2067-2-2020.zip` → `st2067-2b-2020.xsd` | `93ef55d21624f34171a1287a8be771a9e2c15b2f3ba7243c22803162f8d62711` |
| `st2067-3a-2013.xsd` | ST 2067-3:2013 CPL | `st2067-3/20130221-pub/st2067-3-20130221-pub.zip` → `st2067-3-2013.zip` → `st2067-3a-2013.xsd` | `36c2aa65d1995df2b3cc2d1644bc74e908f2d5946d359fd204f40f779f56ceba` |
| `st2067-3a-2016.xsd` | ST 2067-3:2016 CPL | `st2067-3/20160518-pub/st2067-3-20160518-pub.zip` → `st2067-3-2016.zip` → `st2067-3a-2016.xsd` | `a6d7b4221b025c02739936edd8e1bef39f609d1739ceb8632491aeb11274a719` |
| `st2067-3a-2020.xsd` | ST 2067-3:2020 CPL | `st2067-3/20200407-pub/st2067-3-20200407-pub.zip` → `st2067-3-2020.zip` → `st2067-3a-2020.xsd` | `de30426317b1a843804102dc100ec24c90268af7e588dad2b04d04479dc3c129` |
| `st2067-9a-2018.xsd` | ST 2067-9:2018 Sidecar Composition Map | `st2067-9/20180522-pub/st2067-9-20180522-pub.zip` → `st2067-9-2018.zip` → `st2067-9a-2018.xsd` | `899b8c311c4563288078f7b89b5b4f582c006206926a9c6ffff5a537e3be743d` |
| `st2067-21a-2016.xsd` | ST 2067-21:2016 App #2E | `st2067-21/20160518-pub/st2067-21-20160518-pub.zip` → `st2067-21-2016.zip` → `st2067-21a-2016.xsd` | `acff33915ae66b16354b08ca8fa49ae63e757287af0f74fdf20320962c670c0b` |
| `st2067-21a-2020.xsd` | ST 2067-21:2020 App #2E | `st2067-21/20200407-pub/st2067-21-20200407-pub.zip` → `st2067-21-2020.zip` → `st2067-21a-2020.xsd` | `c2d102054a980fc7f0966e1a48d2eceec50068759237dc58a2d96c59ddd21baf` |
| `st2067-21a-2023.xsd` | ST 2067-21:2023 and 2026 App #2E | `st2067-21/20221124-pub/st2067-21-20221124-pub.zip` → `st2067-21a-2023.zip` → `st2067-21a-2023.xsd` | `c2d102054a980fc7f0966e1a48d2eceec50068759237dc58a2d96c59ddd21baf` |
| `st2067-100a-2014.xsd` | ST 2067-100:2014 OPL | `st2067-100/20141212-pub/st2067-100-20141212-pub.zip` → `st2067-100-2014.zip` → `st2067-100a-2014.xsd` | `a35f3b057ca255757d2e1927c45c5c3b5c48837622bded5d5bbfec16f225d23b` |
| `st2067-101a-2014.xsd` | ST 2067-101:2014 Lanczos (Annex A) | `st2067-101/20141212-pub/st2067-101-20141212-pub.zip` → `st2067-101-2014.zip` → `st2067-101a-2014.xsd` | `465d2f0a8329b339a3ae2ae18a7990206dcaac1379b3ebaba0ffd462e932d405` |
| `st2067-101b-2014.xsd` | ST 2067-101:2014 Pixel Decoder | `st2067-101/20141212-pub/st2067-101-20141212-pub.zip` → `st2067-101-2014.zip` → `st2067-101b-2014.xsd` | `a3c73852849412e7b9a2e7240f63a03b1c84871122097641139d052846afcb4a` |
| `st2067-101c-2014.xsd` | ST 2067-101:2014 Pixel Encoder | `st2067-101/20141212-pub/st2067-101-20141212-pub.zip` → `st2067-101-2014.zip` → `st2067-101c-2014.xsd` | `066d725f4ec4e1b600ff8a93bb6b64deff46cb0b295eaad0011a576b2b8ec6d3` |
| `st2067-101d-2014.xsd` | ST 2067-101:2014 Image Scale | `st2067-101/20141212-pub/st2067-101-20141212-pub.zip` → `st2067-101-2014.zip` → `st2067-101d-2014.xsd` | `3ca210de56674ed9a9a8338461aaa7a4c239c6a9190fa686a733e5f7a70b2d35` |
| `st2067-101e-2014.xsd` | ST 2067-101:2014 ColorEncodingType | `st2067-101/20141212-pub/st2067-101-20141212-pub.zip` → `st2067-101-2014.zip` → `st2067-101e-2014.xsd` | `2e44a2de45a5dbd00742d214a485dd8373f69abc7455671b39547e42f2d8ddef` |
| `st2067-101f-2014.xsd` | ST 2067-101:2014 Image Crop | `st2067-101/20141212-pub/st2067-101-20141212-pub.zip` → `st2067-101-2014.zip` → `st2067-101f-2014.xsd` | `e76e0d1f3dfbea4894a4b816d9ca435b19469aed64183e047ad8aa18aa9259ec` |
| `st2067-101a-2018.xsd` | ST 2067-101:2018 Lanczos (Annex A) | `st2067-101/20180222-pub/st2067-101-20180222-pub.zip` → `st2067-101-2018.zip` → `st2067-101a-2018.xsd` | `2b972e875b49584299bf2bd8c135997616a1a96f1afa3135721bef2967a94f8e` |
| `st2067-101b-2018.xsd` | ST 2067-101:2018 Pixel Decoder | `st2067-101/20180222-pub/st2067-101-20180222-pub.zip` → `st2067-101-2018.zip` → `st2067-101b-2018.xsd` | `31a05f6ffc785df01fe4f3f9ac13787a88efe82bd7fac07f7dd4338759d3bd22` |
| `st2067-101c-2018.xsd` | ST 2067-101:2018 Pixel Encoder | `st2067-101/20180222-pub/st2067-101-20180222-pub.zip` → `st2067-101-2018.zip` → `st2067-101c-2018.xsd` | `0cb0b43fa3279076a9fd5aa8074d8c71e4434c093a5105c812d4d454708d9ea3` |
| `st2067-101d-2018.xsd` | ST 2067-101:2018 Image Scale | `st2067-101/20180222-pub/st2067-101-20180222-pub.zip` → `st2067-101-2018.zip` → `st2067-101d-2018.xsd` | `ccc26ed85bb45f49732fe4de012ef1e5ac3fe5361fbd3a320ae28250f7ca033f` |
| `st2067-101e-2018.xsd` | ST 2067-101:2018 ColorEncodingType | `st2067-101/20180222-pub/st2067-101-20180222-pub.zip` → `st2067-101-2018.zip` → `st2067-101e-2018.xsd` | `e27fa2cf9ad9e0413186ff3b6865637f80a38de8ae4375e2399c4f2d4456653f` |
| `st2067-101f-2018.xsd` | ST 2067-101:2018 Image Crop | `st2067-101/20180222-pub/st2067-101-20180222-pub.zip` → `st2067-101-2018.zip` → `st2067-101f-2018.xsd` | `bdc9882fbd133d01ab71cb6e010310f2d55af64dab1711b9abfa011ce724a2b7` |
| `st2067-102a-2014.xsd` | ST 2067-102:2014 Pixel Color Schemes | `st2067-102/20141212-pub/st2067-102-20141212-pub.zip` → `st2067-102-2014.zip` → `st2067-102a-2014.xsd` | `e972ed098c3487f45408bb0f8fdbdd650fab6f4d3aad47f80bba5f2c5d81770b` |
| `st2067-102a-2017.xsd` | ST 2067-102:2017 Pixel Color Schemes | `st2067-102/20170830-pub/st2067-102-20170830-pub.zip` → `st2067-102-2017.zip` → `st2067-102a-2017.xsd` | `9e823a100272685a488792df6eaf2a63a0e2dfcb34c1bee4b4735a9ed8b846b2` |
| `st2067-102a-2022.xsd` | ST 2067-102:2022 Pixel Color Schemes | `st2067-102/20220404-pub/st2067-102-20220404-pub.zip` → `st2067-102a-2022.zip` → `st2067-102a-2022.xsd` | `12ae6af0e0030d0d62b5557d5c554490d22f5af88c4f13e07f9f2fbf08abb6c9` |
| `st2067-103b-2014.xsd` | ST 2067-103:2014 Audio Routing and Mixing | `st2067-103/20141212-pub/st2067-103-20141212-pub.zip` → `st2067-103-2014.zip` → `st2067-103b-2014.xsd` | `6eb41d7873455d57d4b00a66a291c4bd47405eda9355b970964e9bd8ded1b0d2` |
| `st2067-103b-2021.xsd` | ST 2067-103:2021 Audio Routing and Mixing | `st2067-103/20201109-pub/st2067-103-20201109-pub.zip` → `st2067-103-2021.zip` → `st2067-103b-2021.xsd` | `fc0132b3dcb06a864fef87957ecbccf541a9c685ad717cee9fd98951554d8e09` |
| `st2067-202a-2023.xsd` | ST 2067-202:2023 ISXD | `st2067-202/20221124-pub/st2067-202-20221124-pub.zip` → `st2067-202a-2023.xsd` (no inner zip) | `04cedb3aea148d16fee027a9470538cc565649c3b8942f02cffd6ccfecafc9d3` |
| `st2067-203a-2023.xsd` | ST 2067-203:2023 MGA S-ADM | `st2067-203/20230927-pub/st2067-203-20230927-pub.zip` → `st2067-203a-2023.xsd` (no inner zip) | `fed8b9e6cf86b5476c3e69cb866432511ca580f30e2dd5e229cc90fc7e142324` |
| `st2067-204a-2026-05.xsd` | ST 2067-204:2026-05 ADM Audio | `st2067-204/20260527-pub/st2067-204-20260527-pub.zip` → `st2067-204a-2026-05.xsd` (no inner zip) | `55e45b807bf448973e064465451573e96008333e4305806317e74033725dd0ad` |
| `st433b-2008-am1-2011.xsd` | ST 433:2008 Amendment 1:2011, dcml types | `st433/20111205-am1-pub/st433-20111205-am1-pub.zip` → `st0433-Am1-2011.zip` → `st433b-2008-am1-2011.xsd` | `858b0f2e3d4677bf1a60448bc42df000cca33ce7af2345fe64814f265e471db3` |
| `SMPTE-429-8-PKL-2007.xsd` | ST 429-8:2007 §7 Packing List | none: the publication holds only the standard (see below) | `662e27b3e5c5f961217be0e34882824b568975427d4bae1454e924ac9e8a5459` |
| `st429-9-2014.xsd` | ST 429-9:2014 §11 Asset Map and Volume Index | none: transcribed from §11 of the standard (see below) | `dd792ae8a532d281ab2d0ccbe729dcda8057b8156f6a9c2f29ff372429886219` |
| `xmldsig-core-schema.xsd` | W3C XML Signature, 2nd ed., rev. 1.2 | <https://www.w3.org/TR/xmldsig-core/xmldsig-core-schema.xsd> | `d102ad3df7664c307e0c2c776ba4a90513b1969974d8a940bae1a77f9f21e15d` |

Zip paths are relative to `https://pub.smpte.org/doc/`. `CHECKSUMS` holds the
same hashes (`shasum -a 256 -c CHECKSUMS`). `.github/workflows/xsd-drift.yml`
downloads the zips every week and compares (see
`specs/comparisons/_tools/check_xsd_drift.py`).

## Notes per file

- **Byte-identical before.** Every file imferno vendored before was compared
  with its official element: all were byte-identical. `imf-cpl.xsd` was
  renamed `st2067-3a-2013.xsd`, its name in the ST 2067-3:2013 publication.
- **dcml types.** The IMF schemas import
  `http://www.smpte-ra.org/schemas/433/2008/dcmlTypes/` (trailing slash). The
  element of ST 433:2008 itself (`dcmlTypes.xsd`) has the namespace without
  the slash; Amendment 1:2011 corrects it, so its element is vendored. It
  replaces `dcml-types-stub.xsd`, imferno's own three-type stub. imferno
  inlines `UUIDType`, `UserTextType` and `RationalType` from it into each
  schema it validates with; their declarations are the same as the stub's.
- **ST 2067-2:2020 Annex J Packing List.** The 2020 element declares the same
  as the 2016 one, in the same namespace, except that the `urn:uuid:` pattern
  of `Id` is broken over two lines (a line break before the last group). An
  XML processor reads that line break as a space, so no UUID matches the
  pattern. imferno validates a Packing List against the 2016 element and
  reports a finding in the package's edition; `tests/xsd_editions.rs` holds
  the 2020 element, with that line break taken out, to the 2016 one.
- **ST 2067-21 2020, 2023 and 2026.** Each edition publishes its own element.
  `st2067-21a-2020.xsd` and `st2067-21a-2023.xsd` are the same bytes; they
  differ from the 2016 element only in the edition named in the header
  comment. The ST 2067-21:2026 publication (`20260723-pub`) carries
  `elements/st2067-21a-2023.xsd` with CRLF line ends turned into LF, the same
  text otherwise; the 2023 file stands for it. imferno validates MaxCLL and
  MaxFALL against the 2016 element and reports a finding in the App #2E
  edition of the CPL; `tests/xsd_editions.rs` holds the later elements to it.
- **ST 2067-202, 203, 204.** These publications have no inner zip; the
  element sits next to the standard in the outer zip. The ST 2067-204
  publication also carries an example MXF file (`st2067-204b-2026-05.mxf`),
  not vendored.
- **OPL macros: ST 2067-101, 102, 103.** A `Macro` of an OPL is declared as
  the abstract MacroType of ST 2067-100 and names its type with `xsi:type`
  from another namespace. imferno validates each macro against the OPL
  schema with the schemas of one edition merged into it (`src/xsd/macros.rs`):
  ST 2067-101:2014 with ST 2067-102:2014 and 2017, ST 2067-101:2018 with
  ST 2067-102:2022, or ST 2067-103. The types of ST 2067-102:2014 and 2017
  derive from the ColorEncodingType of ST 2067-101:2014, those of 2022 from
  that of ST 2067-101:2018; 2017 and 2022 share a namespace, so a FillColor
  type in it is read in the edition of its crop macro. ST 2067-103:2014 and
  2021 share a namespace and declare the same; imferno validates with the
  2014 element and reports a finding in the edition the OPL follows (its MCA
  dictionary keyword); `tests/xsd_editions.rs` holds the 2021 element to the
  2014 one.
- **ST 2067-101:2014 pixel decoder.** `st2067-101b-2014.xsd` declares its
  target namespace with a space in front of the URI, as Table 2 of the
  standard prints it. OPLs use the URI without the space; imferno reads it
  so.
- **Rewritten for uppsala from crates.io.** imferno's builds use a
  patched uppsala (feature `uppsala-patched`) that checks the macro
  schemas as written. uppsala 0.12 from crates.io does not check three of
  their constructs, so a build without the feature rewrites them at
  validation time, not in the files (`for_uppsala` in
  `src/xsd/macros.rs`): LanczosType (a complex-content extension with no
  particles) gets an empty sequence; each ST 2067-102 type (a
  simple-content restriction of ColorEncodingType by a triplet type)
  becomes a simple-content extension of its triplet type, with FillColor
  declared without a type; and each triplet type (a list of an anonymous
  item type, restricted to three items) is split into a named item type
  and a named list type. Only in that build, a FillColor whose `xsi:type`
  does not derive from ColorEncodingType is not reported by the schema
  check.
- **ST 429-8:2007.** The publication (`st429-8/20070625-pub`) holds only the
  standard. `SMPTE-429-8-PKL-2007.xsd` is the copy the SMPTE Registration
  Authority serves for the ST 429-8 namespace, vendored unmodified on
  2026-05-27 (commit 05c61ffbe). Its declarations are those of §7 of the
  standard.
- **ST 429-9:2014.** The publication (`st429-9/20141124-pub`) holds only the
  standard. `st429-9-2014.xsd` is transcribed from the XML Schema printed in
  §11; the one pattern the standard prints across two lines is joined.

## Not vendored

| Standard | Why |
|---|---|
| ST 2067-201 (IAB) 2019, 2021, 2026 | No XSD element. The 2019 publication carries register XML files (`st2067-201a-elements.xml`, `-b-groups.xml`, `-c-labels.xml`); the 2021 and 2026 publications carry none. The IABSequence schema is printed in the standard (Table 5.1). |
| ST 2067-21:2014 | The 2014 edition publishes no element (no MaxCLL / MaxFALL). |
| ST 2067-3 `st2067-3b-*.xml`, ST 2067-9 `st2067-9b/c-2018.xml`, ST 2067-103 `st2067-103a-*.xml`, ST 433 `DeviceDescExample.xml` | Example documents, not schemas. |

## Licence

SMPTE licenses the XML schemas of its engineering documents under the
BSD 3-Clause License (the readme in each publication). Most files also carry
the notice in their header. The repository's `THIRD-PARTY-NOTICES` gives the
notice and lists every vendored file.
