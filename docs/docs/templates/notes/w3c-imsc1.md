---
status: Partial
---

IMSC 1.0 applies to the timed text document of a Timed Text Track File under
ST 2067-2:2016, IMSC 1.1 under :2020; ST 2067-2:2013 cites SMPTE-TT instead.
Reported under IMSC: a document that is not well-formed XML (and then none of
the other timed text checks run), entity declarations and references in an
IMSC 1.1 document (a warning), an image the document references that is not a
PNG file (IMSC 1.1; under 2016 ST 2067-2 reports it), and an image whose pHYs
chunk gives pixels that are not square. Also reported, from the attributes
and elements as written: values of the IMSC extension attributes
(ittp:aspectRatio, ittp:progressivelyDecodable, itts:forcedDisplay, and in
IMSC 1.1 ittp:activeArea, itts:fillLineGap, and ittp:aspectRatio beside
ttp:displayAspectRatio); c units outside ebutts:linePadding, negative
lengths, the units of tts:origin and tts:position, rw and rh on the wrong
axis, more than 4 text shadows and white space in tts:fontFamily; a region
without a tts:extent in the allowed units; image features in a Text Profile
document, an anamorphic font size or a blurred outline; nested divs,
smpte:backgroundImageHorizontal/Vertical and smpte:image in an Image Profile
document; and, as warnings, mixed clock and offset times (IMSC 1.0) and text
or images with no timing on themselves or above them. The profile is the one
the Timed Text Descriptor names. As ST 2067-2 §5.4.2 requires it, reported
under ST 2067-2: the parameter attributes these profiles prohibit (clock mode,
drop mode, marker mode, pixel aspect ratio, sub-frame rate, a time base other
than media), ttp:frameRate, ttp:tickRate and the root tts:extent where the
document needs them, and no text in a document whose descriptor names an
Image Profile. Not checked: inherited and computed styles, the other features
of the feature tables, region geometry and the Hypothetical Render Model,
which need a full IMSC validator.
