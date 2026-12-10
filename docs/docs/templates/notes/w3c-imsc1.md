---
status: Partial
---

IMSC 1.0 applies to the timed text document of a Timed Text Track File under
ST 2067-2:2016, IMSC 1.1 under :2020; ST 2067-2:2013 cites SMPTE-TT instead.
Reported under IMSC: a document that is not well-formed XML (and then none of
the other timed text checks run), entity declarations and references in an
IMSC 1.1 document (a warning), an image the document references that is not a
PNG file (IMSC 1.1; under 2016 ST 2067-2 reports it), and an image whose pHYs
chunk gives pixels that are not square. As ST 2067-2 §5.4.2 requires it,
reported under ST 2067-2: the parameter attributes these profiles prohibit
(clock mode, drop mode, marker mode, pixel aspect ratio, sub-frame rate, a
time base other than media), ttp:frameRate, ttp:tickRate and the root
tts:extent where the document needs them, and no text in a document whose
descriptor names an Image Profile. Not checked: the other features and their
values, the layout and the Hypothetical Render Model, which need a full IMSC
validator.
