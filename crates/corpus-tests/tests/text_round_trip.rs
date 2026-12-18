//! Free text written by the builder reads back as written: `xs:string`
//! values (ContentTitle, Annotation, LabelText, AnnotationText) keep their
//! surrounding whitespace, markup characters and line ends through
//! builder → XML → imferno-core.

use imferno_builder::opl_scm::OplSpec;
use imferno_builder::{Imp, Recipe};
use imferno_core::assetmap::{parse_assetmap, parse_opl, parse_pkl};
use imferno_core::cpl::parse_cpl;

const TEXT: &str = "  Fish & Chips <director's cut> \"v2\"\r\n\tline two  ";

fn package() -> Vec<(String, Vec<u8>)> {
    let recipe = Recipe::preset("app2e2020-base", 1).unwrap();
    let mut imp = Imp::from_recipe(&recipe).unwrap();
    imp.case = None; // the Annotations then carry the title
    imp.title = TEXT.to_string();
    imp.opls.push(OplSpec {
        cpl: 0,
        macros: Vec::new(),
    });
    imp.write_to_memory()
}

fn doc<'a>(files: &'a [(String, Vec<u8>)], root: &str) -> &'a str {
    files
        .iter()
        .map(|(_, b)| std::str::from_utf8(b).unwrap_or(""))
        .find(|x| x.contains(&format!("<{root} ")) || x.contains(&format!("<{root}>")))
        .unwrap_or_else(|| panic!("no {root}"))
}

#[test]
fn free_text_reads_back_as_written() {
    let files = package();

    let cpl = parse_cpl(doc(&files, "CompositionPlaylist")).unwrap();
    assert_eq!(cpl.content_title.text, TEXT);
    assert_eq!(cpl.annotation.as_ref().unwrap().text, TEXT);
    let version = &cpl.content_version_list.as_ref().unwrap().content_versions[0];
    assert_eq!(version.label_text.as_ref().unwrap().text, TEXT);

    let pkl = parse_pkl(doc(&files, "PackingList")).unwrap();
    assert_eq!(pkl.annotation_text.as_deref(), Some(TEXT));

    let map = parse_assetmap(doc(&files, "AssetMap")).unwrap();
    assert_eq!(map.annotation_text.as_deref(), Some(TEXT));

    let opl = parse_opl(doc(&files, "OutputProfileList")).unwrap();
    assert_eq!(opl.annotation.as_deref(), Some(TEXT));
}
