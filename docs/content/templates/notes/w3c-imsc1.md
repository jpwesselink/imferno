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
ttp:displayAspectRatio); a document marked progressively decodable that has
timing in head or inside a p, or refers to an element further on; ittm:altText
that is not plain text in a metadata element, and (IMSC 1.1) ittm:altText
beside altText metadata items; c units outside ebutts:linePadding, negative
lengths, the units of tts:origin and tts:position, rw and rh on the wrong
axis, more than 4 text shadows and white space in tts:fontFamily; a region
without a tts:extent in the allowed units; image features in a Text Profile
document, an anamorphic font size or a blurred outline; in an Image Profile
document the text features its table prohibits (tts:color, tts:fontSize,
tts:textAlign and the rest), nested divs, smpte:backgroundImageHorizontal/Vertical
and smpte:image, and under IMSC 1.1 an image element outside a div, more than
one in a div, without src or type, or inside a div with a background image;
ttp:profile and ebuttm:conformsToStandard elements that claim both the Text
and the Image Profile (IMSC 1.0); and, as warnings, mixed clock and offset
times (IMSC 1.0), text or images with no timing on themselves or above them,
images with no text alternative, and profile signalling that IMSC recommends
against or that names another profile than the descriptor (ttp:profile and
ebuttm:conformsToStandard under IMSC 1.0, ttp:contentProfiles under IMSC 1.1).
With styles resolved as TTML1 (IMSC 1.0) or TTML2 (IMSC 1.1) resolves them,
through referenced, nested and inherited styles and the region the content
is flowed into: a region that reaches outside the root container; in a Text
Profile document a span whose text outline is thicker than a tenth of its
font size, (IMSC 1.1) ruby aligned other than center or spaceAround, and, as
warnings, a paragraph whose line height is left to the initial value (IMSC
1.0) or is normal (IMSC 1.1) and (IMSC 1.0) a tts:lineHeight of normal; in an
Image Profile document a background image that is not the size of the px
extent of its region and (IMSC 1.1) an image element without a tts:extent,
or with one that is not that of its region or the size of its image.
From the intermediate synchronic documents, worked out from the timing of the
body and the regions and the styles of each region: two presented regions
that overlap, more than 4 regions presented at once, in an Image Profile
document a region that holds two divs at once or a div without an image, and
a document marked progressively decodable whose paragraphs are shown out of
document order; only what holds however the document is read is reported,
so a region whose styles change in time is never counted as presented.
The Hypothetical Render Model is run over the intermediate synchronic
documents: a document that cannot be painted in time from the first one on,
or whose glyphs overflow the glyph buffer, is an error; one that takes more
than the initial painting delay to paint from scratch, which fails a sequence
that starts there, a warning. Where the model leaves a choice (which glyphs
count as the same, white space, repeated documents) imferno takes the one that
paints fastest, so a finding holds under every reading. A glyph gets the slow
copy of scripts other than Latin, Greek, Cyrillic and Hebrew only when imferno
is sure of its script (its own list of letter ranges: Arabic, Indic, Thai,
Hangul, kana, CJK ideographs and the like); any other character gets the fast
copy. The model is not run on a document with animation or content in no
region. The character sets of Annex B are not checked: the set of each
language includes CLDR sets, which are not included in imferno.
The document is also checked as a TTML document of the edition IMSC cites:
TTML1 (Second Edition) under IMSC 1.0, TTML2 under IMSC 1.1. Foreign elements
are left out first, as TTML does. Reported: prefixes that are not declared and
other breaks of the XML namespace rules; elements in the wrong place, order or
number, and text where an element takes none; missing required attributes
(xml:lang on tt, for one); attribute values without their TTML syntax (time
expressions, lengths, colours, keywords, parameters); xml:id values that are
not names or are used twice; and style, region and agent references that name
no element or one of the wrong kind, or loop. Under IMSC 1.0 a TTML attribute
on an element that does not define it (tts:color on head, for one) is a
warning; TTML2 leaves such attributes out, so IMSC 1.1 does not report them.
The profile is the one the Timed Text Descriptor
names. As ST 2067-2 §5.4.2 requires it, reported under ST 2067-2: the
parameter attributes these profiles prohibit (clock mode, drop mode, marker
mode, pixel aspect ratio, sub-frame rate, a time base other than media),
ttp:frameRate, ttp:tickRate and the root tts:extent where the document needs
them, and no text in a document whose descriptor names an Image Profile. Not
checked: the styles a set element gives for part of the time, most of the
TTML2 features IMSC 1.1 leaves out, inline regions, the size of the decoded
image buffer of the Hypothetical Render Model, and the character sets of
Annex B.
