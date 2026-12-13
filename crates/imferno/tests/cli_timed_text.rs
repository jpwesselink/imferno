//! `imferno validate <file.ttml>`: a timed text document validated on its
//! own, not in a Timed Text Track File.

use std::path::Path;
use std::process::{Command, Output};

fn run(args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_imferno"))
        .args(args)
        .output()
        .expect("run imferno")
}

fn json(out: &Output) -> serde_json::Value {
    serde_json::from_slice(&out.stdout).unwrap_or_else(|e| {
        panic!(
            "stdout is not JSON ({e}); stderr: {}",
            String::from_utf8_lossy(&out.stderr)
        )
    })
}

/// Every finding of a `--format json` result: (code, detail).
fn findings(result: &serde_json::Value) -> Vec<(String, String)> {
    ["critical", "errors", "warnings", "info"]
        .iter()
        .flat_map(|k| {
            result["validation"][k]
                .as_array()
                .cloned()
                .unwrap_or_default()
        })
        .map(|i| {
            (
                i["code"].as_str().unwrap_or_default().to_string(),
                i["detail"].as_str().unwrap_or_default().to_string(),
            )
        })
        .collect()
}

fn has(result: &serde_json::Value, suffix: &str) -> bool {
    findings(result).iter().any(|(c, _)| c.ends_with(suffix))
}

fn detail_of(result: &serde_json::Value, suffix: &str) -> String {
    findings(result)
        .into_iter()
        .find(|(c, _)| c.ends_with(suffix))
        .map(|(_, d)| d)
        .unwrap_or_else(|| panic!("no {suffix} in {:?}", findings(result)))
}

fn validate(path: &Path, extra: &[&str]) -> serde_json::Value {
    let p = path.to_str().unwrap();
    let mut args = vec!["validate", p, "--format", "json", "--exit-zero"];
    args.extend_from_slice(extra);
    let out = run(&args);
    assert!(
        out.status.success(),
        "exit {:?}: {}",
        out.status,
        String::from_utf8_lossy(&out.stderr)
    );
    json(&out)
}

const NS: &str = "xmlns=\"http://www.w3.org/ns/ttml\" \
    xmlns:ttp=\"http://www.w3.org/ns/ttml#parameter\" \
    xmlns:tts=\"http://www.w3.org/ns/ttml#styling\" \
    xmlns:ttm=\"http://www.w3.org/ns/ttml#metadata\" \
    xmlns:smpte=\"http://www.smpte-ra.org/schemas/2052-1/2010/smpte-tt\"";

/// A text document without profile signalling: a px length and no
/// tts:extent on tt (ST 2067-2 §5.4.2 TimedTextImscParameterMissing).
fn text_doc(attrs: &str) -> String {
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<tt {NS} xml:lang=\"en\" {attrs}>\n\
         <head><layout><region xml:id=\"r1\" tts:origin=\"10% 80%\" tts:extent=\"80% 15%\"/></layout></head>\n\
         <body region=\"r1\"><div><p begin=\"0s\" end=\"2s\" tts:fontSize=\"20px\" tts:lineHeight=\"125%\">Hello</p>\
         <p begin=\"2s\" end=\"4s\" tts:lineHeight=\"125%\">World</p></div></body>\n</tt>\n"
    )
}

fn write(dir: &Path, name: &str, text: &str) -> std::path::PathBuf {
    let p = dir.join(name);
    if let Some(parent) = p.parent() {
        std::fs::create_dir_all(parent).unwrap();
    }
    std::fs::write(&p, text).unwrap();
    p
}

#[test]
fn text_profile_with_flags() {
    let tmp = tempfile::tempdir().unwrap();
    let doc = write(tmp.path(), "subs.ttml", &text_doc(""));
    let r = validate(&doc, &["--imsc", "1.1", "--imsc-profile", "text"]);
    assert_eq!(r["document"]["kind"], "ttml");
    let tt = &r["timed_text"];
    assert_eq!(tt["imsc"], "1.1");
    assert_eq!(tt["imsc_from"], "option");
    assert_eq!(tt["ttml"], "TTML2");
    assert_eq!(tt["profile"], "text");
    assert_eq!(tt["profile_from"], "option");
    assert_eq!(tt["summary"]["regions_total"], 1);
    assert_eq!(tt["summary"]["isds_total"], 2);
    assert!(
        has(&r, "TimedTextImscParameterMissing"),
        "{:?}",
        findings(&r)
    );
    assert!(has(&r, "PackageChecksNotRun"));
    assert!(!has(&r, "TimedTextDocumentNotChecked"));
    assert_eq!(r["validation"]["is_compliant"], false);
    assert_eq!(r["validation"]["is_fully_validated"], false);
    // Under IMSC 1.0: the TTML1 edition, the same ST 2067-2 finding.
    let r = validate(&doc, &["--imsc", "1.0", "--imsc-profile", "text"]);
    assert_eq!(r["timed_text"]["ttml"], "TTML1 Second Edition");
    assert!(has(&r, "ST2067-2:2016:5.4.2/TimedTextImscParameterMissing"));

    // The summary header.
    let out = run(&[
        "validate",
        doc.to_str().unwrap(),
        "--imsc",
        "1.1",
        "--imsc-profile",
        "text",
    ]);
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(text.contains("IMSC 1.1 (given)"), "{text}");
    assert!(text.contains("Text Profile (given)"), "{text}");
    assert!(
        text.contains("1 region(s), 2 intermediate synchronic document(s)"),
        "{text}"
    );
    assert_eq!(out.status.code(), Some(1));
}

#[test]
fn version_and_profile_from_the_document() {
    let tmp = tempfile::tempdir().unwrap();
    let doc = write(
        tmp.path(),
        "subs.ttml",
        &text_doc(
            "ttp:contentProfiles=\"http://www.w3.org/ns/ttml/profile/imsc1.1/text\" \
             tts:extent=\"1920px 1080px\"",
        ),
    );
    let r = validate(&doc, &[]);
    let tt = &r["timed_text"];
    assert_eq!(tt["imsc"], "1.1");
    assert_eq!(tt["imsc_from"], "document");
    assert!(
        tt["imsc_detail"]
            .as_str()
            .unwrap()
            .contains("ttp:contentProfiles"),
        "{tt}"
    );
    assert_eq!(tt["profile"], "text");
    assert_eq!(tt["profile_from"], "document");
    assert!(!has(&r, "TimedTextImscParameterMissing"));
    assert!(!has(&r, "TimedTextDocumentNotChecked"));
    // A flag wins over the signalling.
    let r = validate(&doc, &["--imsc", "1.0"]);
    assert_eq!(r["timed_text"]["imsc"], "1.0");
    assert_eq!(r["timed_text"]["imsc_from"], "option");
    // Under 1.0 only 1.0 designators name the profile.
    assert_eq!(r["timed_text"]["profile_from"], "unknown");
    assert!(has(&r, "TimedTextDocumentNotChecked"));
}

#[test]
fn imsc_1_1_takes_the_profile_from_1_0_designators() {
    let tmp = tempfile::tempdir().unwrap();
    let doc = write(
        tmp.path(),
        "subs.ttml",
        &text_doc(
            "ttp:profile=\"http://www.w3.org/ns/ttml/profile/imsc1/text\" \
             tts:extent=\"1920px 1080px\"",
        ),
    );
    // Read from the document: only IMSC 1.0 is signalled, so it is checked
    // as IMSC 1.1, with a notice saying so and how to check it as 1.0.
    let r = validate(&doc, &[]);
    let tt = &r["timed_text"];
    assert_eq!(tt["imsc"], "1.1");
    assert_eq!(tt["imsc_from"], "document");
    assert!(
        tt["imsc_detail"]
            .as_str()
            .unwrap()
            .contains("--imsc 1.0 checks it as IMSC 1.0"),
        "{tt}"
    );
    assert_eq!(tt["profile"], "text");
    assert!(has(&r, "TimedTextImscVersionAssumed"), "{:?}", findings(&r));
    let out = run(&["validate", doc.to_str().unwrap()]);
    let text = String::from_utf8_lossy(&out.stdout);
    assert!(
        text.contains("names the profile a processor needs"),
        "{text}"
    );
    // --imsc 1.0 checks it as IMSC 1.0, without the notice.
    let r = validate(&doc, &["--imsc", "1.0"]);
    assert_eq!(r["timed_text"]["imsc"], "1.0");
    assert_eq!(r["timed_text"]["profile"], "text");
    assert!(
        !has(&r, "TimedTextImscVersionAssumed"),
        "{:?}",
        findings(&r)
    );
    // Given 1.1: the 1.0 Text Profile designator names the 1.1 Text Profile.
    let r = validate(&doc, &["--imsc", "1.1"]);
    let tt = &r["timed_text"];
    assert_eq!(tt["imsc"], "1.1");
    assert_eq!(tt["profile"], "text");
    assert_eq!(tt["profile_from"], "document");
    assert!(
        tt["profile_detail"]
            .as_str()
            .unwrap()
            .contains("which the IMSC 1.1 one includes"),
        "{tt}"
    );
    assert!(
        !has(&r, "TimedTextDocumentNotChecked"),
        "{:?}",
        findings(&r)
    );
}

#[test]
fn unknown_version_is_an_info_and_only_well_formedness_runs() {
    let tmp = tempfile::tempdir().unwrap();
    let doc = write(tmp.path(), "subs.ttml", &text_doc(""));
    let r = validate(&doc, &[]);
    let tt = &r["timed_text"];
    assert!(tt["imsc"].is_null());
    assert_eq!(tt["imsc_from"], "unknown");
    assert!(tt["profile"].is_null());
    let all = findings(&r);
    let codes: Vec<&str> = all.iter().map(|(c, _)| c.as_str()).collect();
    assert_eq!(
        codes,
        [
            "IMFERNO:Mxf/TimedTextDocumentNotChecked",
            "IMFERNO:Package/PackageChecksNotRun"
        ],
        "{all:?}"
    );
    assert_eq!(r["validation"]["is_compliant"], true);
    assert_eq!(r["validation"]["is_fully_validated"], false);
    // Not well-formed: a ParseError.
    let bad = write(
        tmp.path(),
        "bad.ttml",
        "<tt xmlns=\"http://www.w3.org/ns/ttml\"><body>",
    );
    let r = validate(&bad, &[]);
    assert!(has(&r, "ParseError"), "{:?}", findings(&r));
    // With the version, the IMSC rule of that version.
    let r = validate(&bad, &["--imsc", "1.1"]);
    assert!(has(&r, "DocumentNotWellFormed"), "{:?}", findings(&r));
}

// ─── PNG files ──────────────────────────────────────────────────────────────

fn crc32(bytes: &[u8]) -> u32 {
    let mut c = 0xffff_ffffu32;
    for &b in bytes {
        c ^= u32::from(b);
        for _ in 0..8 {
            c = if c & 1 != 0 {
                0xedb8_8320 ^ (c >> 1)
            } else {
                c >> 1
            };
        }
    }
    !c
}

fn adler32(bytes: &[u8]) -> u32 {
    let (mut a, mut b) = (1u32, 0u32);
    for &x in bytes {
        a = (a + u32::from(x)) % 65521;
        b = (b + a) % 65521;
    }
    (b << 16) | a
}

fn chunk(out: &mut Vec<u8>, kind: &[u8; 4], data: &[u8]) {
    out.extend_from_slice(&(data.len() as u32).to_be_bytes());
    let mut body = kind.to_vec();
    body.extend_from_slice(data);
    out.extend_from_slice(&body);
    out.extend_from_slice(&crc32(&body).to_be_bytes());
}

/// A valid w by h 8-bit greyscale PNG file (stored zlib blocks).
fn png(w: u32, h: u32) -> Vec<u8> {
    let mut raw = Vec::new();
    for _ in 0..h {
        raw.push(0u8);
        raw.extend(std::iter::repeat_n(0u8, w as usize));
    }
    let mut z = vec![0x78, 0x01];
    let blocks: Vec<&[u8]> = raw.chunks(65_535).collect();
    for (i, b) in blocks.iter().enumerate() {
        z.push(u8::from(i + 1 == blocks.len()));
        z.extend_from_slice(&(b.len() as u16).to_le_bytes());
        z.extend_from_slice(&(!(b.len() as u16)).to_le_bytes());
        z.extend_from_slice(b);
    }
    z.extend_from_slice(&adler32(&raw).to_be_bytes());
    let mut out = vec![0x89, b'P', b'N', b'G', 0x0d, 0x0a, 0x1a, 0x0a];
    let mut ihdr = Vec::new();
    ihdr.extend_from_slice(&w.to_be_bytes());
    ihdr.extend_from_slice(&h.to_be_bytes());
    ihdr.extend_from_slice(&[8, 0, 0, 0, 0]);
    chunk(&mut out, b"IHDR", &ihdr);
    chunk(&mut out, b"IDAT", &z);
    chunk(&mut out, b"IEND", &[]);
    out
}

/// An Image Profile document of IMSC 1.1 showing `srcs` with image
/// elements of 64 by 32 pixels, in a region of that size.
fn image_doc(srcs: &[&str]) -> String {
    let divs: String = srcs
        .iter()
        .enumerate()
        .map(|(i, s)| {
            format!(
                "<div begin=\"{i}s\" end=\"{}s\" region=\"r1\">\
                 <metadata><ttm:item name=\"altText\">subtitle {i}</ttm:item></metadata>\
                 <image tts:extent=\"64px 32px\" src=\"{s}\" type=\"image/png\"/></div>",
                i + 1
            )
        })
        .collect();
    format!(
        "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<tt {NS} xml:lang=\"en\" \
         ttp:contentProfiles=\"http://www.w3.org/ns/ttml/profile/imsc1.1/image\" \
         tts:extent=\"640px 480px\">\n\
         <head><layout><region xml:id=\"r1\" tts:origin=\"0px 0px\" tts:extent=\"64px 32px\"/></layout></head>\n\
         <body>{divs}</body>\n</tt>\n"
    )
}

#[test]
fn image_profile_reads_relative_pngs() {
    let tmp = tempfile::tempdir().unwrap();
    std::fs::create_dir_all(tmp.path().join("img")).unwrap();
    std::fs::write(tmp.path().join("img/a.png"), png(64, 32)).unwrap();
    std::fs::write(tmp.path().join("img/b.png"), png(64, 32)).unwrap();
    let doc = write(
        tmp.path(),
        "subs.ttml",
        &image_doc(&["img/a.png", "./img/b.png"]),
    );
    let r = validate(&doc, &[]);
    let tt = &r["timed_text"];
    assert_eq!(tt["profile"], "image");
    assert_eq!(tt["images_referenced"], 2);
    assert_eq!(tt["images_read"], 2);
    let all = findings(&r);
    assert!(
        all.iter().all(|(c, _)| c.ends_with("PackageChecksNotRun")),
        "{all:?}"
    );

    // An image of another size than its image element gives, and one that
    // is no PNG file.
    std::fs::write(tmp.path().join("img/b.png"), png(32, 32)).unwrap();
    std::fs::write(tmp.path().join("img/a.png"), b"not a png").unwrap();
    let r = validate(&doc, &[]);
    let size = detail_of(&r, "ImageElementExtent");
    assert!(size.contains("./img/b.png is 32 by 32 pixels"), "{size}");
    let not_png = detail_of(&r, "ImageNotPng");
    assert!(
        not_png.starts_with("subs.ttml: image img/a.png "),
        "{not_png}"
    );

    // A missing image.
    std::fs::remove_file(tmp.path().join("img/b.png")).unwrap();
    let r = validate(&doc, &[]);
    assert_eq!(r["timed_text"]["images_read"], 1);
    let missing = detail_of(&r, "TimedTextImageMissing");
    assert!(
        missing.contains("./img/b.png: there is no such file"),
        "{missing}"
    );
    assert!(!has(&r, "TimedTextImageNotRead"), "{:?}", findings(&r));
    let warnings = r["validation"]["warnings"].as_array().unwrap();
    assert!(warnings
        .iter()
        .any(|w| w["code"] == "IMFERNO:Mxf/TimedTextImageMissing"));
    assert_eq!(r["validation"]["is_fully_validated"], false);
}

#[test]
fn image_paths_that_leave_the_folder_are_not_read() {
    let tmp = tempfile::tempdir().unwrap();
    std::fs::write(tmp.path().join("outside.png"), png(64, 32)).unwrap();
    let dir = tmp.path().join("doc");
    let abs = tmp.path().join("outside.png");
    let doc = write(
        &dir,
        "subs.ttml",
        &image_doc(&[
            "../outside.png",
            abs.to_str().unwrap(),
            "http://example.com/x.png",
        ]),
    );
    let r = validate(&doc, &[]);
    assert_eq!(r["timed_text"]["images_referenced"], 3);
    assert_eq!(r["timed_text"]["images_read"], 0);
    let d = detail_of(&r, "TimedTextImageNotRead");
    assert!(
        d.contains("../outside.png: its .. steps leave the document's folder"),
        "{d}"
    );
    assert!(d.contains("is an absolute path"), "{d}");
    assert!(d.contains("it has a scheme"), "{d}");
    // Not read by imferno's choice: a notice, not a warning.
    let info = r["validation"]["info"].as_array().unwrap();
    assert!(info
        .iter()
        .any(|w| w["code"] == "IMFERNO:Mxf/TimedTextImageNotRead"));
    assert!(!has(&r, "TimedTextImageMissing"), "{:?}", findings(&r));
    assert_eq!(r["validation"]["is_fully_validated"], false);

    // A symbolic link out of the folder.
    #[cfg(unix)]
    {
        std::os::unix::fs::symlink(tmp.path().join("outside.png"), dir.join("link.png")).unwrap();
        let doc = write(&dir, "linked.ttml", &image_doc(&["link.png"]));
        let r = validate(&doc, &[]);
        let d = detail_of(&r, "TimedTextImageNotRead");
        assert!(d.contains("symbolic link"), "{d}");
    }
}

#[test]
fn as_ttml_and_flag_misuse() {
    let tmp = tempfile::tempdir().unwrap();
    let doc = write(tmp.path(), "notes.xml", &text_doc(""));
    // Told from its root element, whatever its name.
    let r = validate(&doc, &["--imsc", "1.1", "--imsc-profile", "text"]);
    assert_eq!(r["document"]["kind"], "ttml");
    // Another document as ttml: a DocumentTypeMismatch.
    let other = write(tmp.path(), "x.xml", "<root/>");
    let r = validate(&other, &["--as", "ttml"]);
    assert!(has(&r, "DocumentTypeMismatch"), "{:?}", findings(&r));
    // --imsc with another type, or a package, is a usage error.
    let out = run(&[
        "validate",
        doc.to_str().unwrap(),
        "--as",
        "cpl",
        "--imsc",
        "1.1",
    ]);
    assert_eq!(out.status.code(), Some(2));
    let out = run(&["validate", tmp.path().to_str().unwrap(), "--imsc", "1.1"]);
    assert_eq!(out.status.code(), Some(2));
    let out = run(&["validate", other.to_str().unwrap(), "--imsc", "1.2"]);
    assert_eq!(out.status.code(), Some(2));
}
