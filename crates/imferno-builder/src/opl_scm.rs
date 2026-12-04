//! Output Profile Lists (ST 2067-100:2014, with the image macros of
//! ST 2067-101:2014, the color schemes of ST 2067-102:2014 and the audio
//! routing macro of ST 2067-103) and Sidecar Composition Maps
//! (ST 2067-9:2018) of a package, with the sidecar assets they name.
//!
//! The asset Id of each follows the ST 2067-2 edition of the Packing List
//! (§7.3.1 Table 19 in 2016 and 2020; ST 429-8 §6.1, "taken from the asset
//! where possible", in 2013): an OPL is listed under its own Id; an SCM
//! under its own Id in 2013 and 2020, and in 2016 (where Table 19 does not
//! list it) under a Type 5 Id made from its SHA-1 hash, like every other
//! asset Table 19 does not list (a sidecar file). Under 2013 a sidecar file
//! has a version 4 Id derived from the seed.

use sha1::{Digest, Sha1};
use uuid::Uuid;

use crate::edition::Core;
use crate::imp::Imp;
use crate::track_file::EssenceKind;
use crate::xml_edit::{self, Doc};

const OPL_NS: &str = "http://www.smpte-ra.org/schemas/2067-100/2014";
const SCM_NS: &str = "http://www.smpte-ra.org/ns/2067-9/2018";
const XSI_NS: &str = "http://www.w3.org/2001/XMLSchema-instance";
const NS_101: &str = "http://www.smpte-ra.org/schemas/2067-101/2014";
const NS_102: &str = "http://www.smpte-ra.org/schemas/2067-102/2014";
const NS_103: &str = "http://www.smpte-ra.org/schemas/2067-103/2014";
/// ST 2067-2:2016 and 2020 §7.3.1: the Name Space ID of the Type 5 Id of
/// an asset Table 19 does not list.
const TYPE5_NAMESPACE: Uuid = uuid::uuid!("af86b7ec-4cdf-4f9f-820f-6fd8d3003023");

/// A macro of an Output Profile List.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum OplMacro {
    /// ST 2067-101 Pixel Decoder of the picture Virtual Track.
    Decode,
    /// ST 2067-101 Image Crop, with a ST 2067-102 FillColor.
    Crop,
    /// ST 2067-101 Image Scale (Lanczos).
    Scale,
    /// ST 2067-101 Pixel Encoder, with a ST 2067-102 ColorEncoding.
    Encode,
    /// ST 2067-103 Audio Routing and Mixing of the audio Virtual Track:
    /// two output channels, by MCA Tag Symbol.
    Audio,
    /// ST 2067-100 Annex B Preset Macro: the only macro of a Simple OPL.
    Preset,
}

impl OplMacro {
    /// Every macro, by recipe name.
    pub const ALL: [(&'static str, OplMacro); 6] = [
        ("decode", OplMacro::Decode),
        ("crop", OplMacro::Crop),
        ("scale", OplMacro::Scale),
        ("encode", OplMacro::Encode),
        ("audio", OplMacro::Audio),
        ("preset", OplMacro::Preset),
    ];

    /// The macros of an OPL that names none: the image chain and the audio
    /// routing.
    pub const DEFAULT: [&'static str; 5] = ["decode", "crop", "scale", "encode", "audio"];

    pub fn from_name(name: &str) -> Option<OplMacro> {
        Self::ALL.iter().find(|(n, _)| *n == name).map(|(_, m)| *m)
    }

    pub fn name(self) -> &'static str {
        Self::ALL
            .iter()
            .find(|(_, m)| *m == self)
            .map(|(n, _)| *n)
            .expect("listed")
    }

    /// The essence the macro works on, if any.
    pub fn needs(self) -> Option<EssenceKind> {
        match self {
            OplMacro::Decode | OplMacro::Crop | OplMacro::Scale | OplMacro::Encode => {
                Some(EssenceKind::Picture)
            }
            OplMacro::Audio => Some(EssenceKind::Audio),
            OplMacro::Preset => None,
        }
    }
}

/// An Output Profile List: the CPL it applies to (by number) and its
/// macros, in order.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct OplSpec {
    pub cpl: usize,
    pub macros: Vec<OplMacro>,
}

/// A sidecar asset: a small text file of the package, associated with
/// these CPLs (by number).
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SidecarSpec {
    pub role: String,
    pub cpls: Vec<usize>,
}

/// A Sidecar Composition Map and the sidecar assets it lists.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct ScmSpec {
    pub sidecars: Vec<SidecarSpec>,
}

fn urn(u: Uuid) -> String {
    format!("urn:uuid:{u}")
}

fn esc(s: &str) -> String {
    s.replace('&', "&amp;")
        .replace('<', "&lt;")
        .replace('>', "&gt;")
        .replace('"', "&quot;")
}

/// A Type 5 UUID (RFC 4122 §4.3) of `name` in `namespace`.
fn type5(namespace: Uuid, name: &[u8]) -> Uuid {
    let mut h = Sha1::new();
    h.update(namespace.as_bytes());
    h.update(name);
    let d = h.finalize();
    let mut b = [0u8; 16];
    b.copy_from_slice(&d[..16]);
    uuid::Builder::from_sha1_bytes(b).into_uuid()
}

/// ST 2067-2:2016/2020 §7.3.1: the Id of an asset Table 19 does not list,
/// a Type 5 UUID whose name is the SHA-1 hash of the entire asset.
pub fn type5_asset_id(bytes: &[u8]) -> Uuid {
    type5(TYPE5_NAMESPACE, &Sha1::digest(bytes))
}

impl Imp {
    /// The Id of a Virtual Track of CPL `n`: the TrackId of the Sequence
    /// of the Track File of `role`.
    pub fn virtual_track_id(&self, n: usize, role: &str) -> Uuid {
        self.cpl_part_id(n, &format!("{role}/track"))
    }

    /// The Id of Output Profile List `n`.
    pub fn opl_id(&self, n: usize) -> Uuid {
        self.package_id(&format!("opl/{n}"))
    }

    /// The Id of Sidecar Composition Map `n`.
    pub fn scm_id(&self, n: usize) -> Uuid {
        self.package_id(&format!("scm/{n}"))
    }

    pub fn opl_file_name(&self, n: usize) -> String {
        format!("OPL_{}.xml", self.opl_id(n))
    }

    pub fn scm_file_name(&self, n: usize) -> String {
        format!("SCM_{}.xml", self.scm_id(n))
    }

    /// The first Track File of `kind` CPL `n` plays.
    fn cpl_track_of(&self, n: usize, kind: EssenceKind) -> Option<String> {
        let spec = self.cpl_specs().get(n)?.clone();
        spec.track_files.into_iter().find(|r| {
            self.track_files
                .iter()
                .any(|t| t.role == *r && t.kind == kind)
        })
    }

    /// Output Profile List `n` of `spec`.
    pub fn opl_xml(&self, n: usize, spec: &OplSpec) -> String {
        let cpl = spec.cpl;
        let track = |kind| {
            let role = self
                .cpl_track_of(cpl, kind)
                .unwrap_or_else(|| panic!("CPL {cpl} has no {kind:?} Track File for the OPL"));
            format!("cpl/virtual-tracks/{}", self.virtual_track_id(cpl, &role))
        };
        let mut macros = String::new();
        let mut image: Option<String> = None;
        let image_input = |image: &mut Option<String>, name: &str| {
            let input = image.clone().unwrap_or_else(|| track(EssenceKind::Picture));
            *image = Some(format!("macros/{name}/outputs/images"));
            input
        };
        for m in &spec.macros {
            let name = m.name();
            let body = match m {
                OplMacro::Decode => {
                    let input = image_input(&mut image, name);
                    format!(
                        "    <Macro xsi:type=\"pdec:PixelDecoderType\" xmlns:pdec=\"{NS_101}/pixel-decoder\">\n      <Name>{name}</Name>\n      <pdec:InputImageSequence>\n        <pdec:Handle>{input}</pdec:Handle>\n      </pdec:InputImageSequence>\n      <pdec:OutputReferenceImageSequence/>\n    </Macro>\n"
                    )
                }
                OplMacro::Crop => {
                    let input = image_input(&mut image, name);
                    format!(
                        "    <Macro xsi:type=\"crop:ImageCropMacroType\" xmlns:crop=\"{NS_101}/crop-macro\" xmlns:cs=\"{NS_102}\">\n      <Name>{name}</Name>\n      <crop:InputImageSequence>\n        <crop:Handle>{input}</crop:Handle>\n        <crop:ReferenceRectangle>Active</crop:ReferenceRectangle>\n        <crop:Inset>\n          <crop:Left>0</crop:Left>\n          <crop:Right>0</crop:Right>\n          <crop:Top>0</crop:Top>\n          <crop:Bottom>0</crop:Bottom>\n        </crop:Inset>\n      </crop:InputImageSequence>\n      <crop:OutputImageSequence>\n        <crop:Padding>\n          <crop:Left>0</crop:Left>\n          <crop:Right>0</crop:Right>\n          <crop:Top>0</crop:Top>\n          <crop:Bottom>0</crop:Bottom>\n        </crop:Padding>\n        <crop:FillColor xsi:type=\"cs:REC709-RGB-10-ColorEncodingType\">0 0 0</crop:FillColor>\n      </crop:OutputImageSequence>\n    </Macro>\n"
                    )
                }
                OplMacro::Scale => {
                    let input = image_input(&mut image, name);
                    format!(
                        "    <Macro xsi:type=\"ism:ImageScaleMacroType\" xmlns:ism=\"{NS_101}/scale-macro\" xmlns:lanc=\"{NS_101}/lanczos\">\n      <Name>{name}</Name>\n      <ism:InputImageSequence>\n        <ism:Handle>{input}</ism:Handle>\n      </ism:InputImageSequence>\n      <ism:OutputImageSequence>\n        <ism:Height>1080</ism:Height>\n        <ism:Width>1920</ism:Width>\n        <ism:BoundaryCondition>null</ism:BoundaryCondition>\n        <ism:Algorithm xsi:type=\"lanc:LanczosType\" parameterA=\"3\"/>\n      </ism:OutputImageSequence>\n    </Macro>\n"
                    )
                }
                OplMacro::Encode => {
                    let input = image_input(&mut image, name);
                    format!(
                        "    <Macro xsi:type=\"penc:PixelEncoderType\" xmlns:penc=\"{NS_101}/pixel-encoder\">\n      <Name>{name}</Name>\n      <penc:InputReferenceImageSequence>\n        <penc:Handle>{input}</penc:Handle>\n      </penc:InputReferenceImageSequence>\n      <penc:OutputImageSequence>\n        <penc:ColorEncoding>{NS_102}#REC709-RGB-10</penc:ColorEncoding>\n      </penc:OutputImageSequence>\n    </Macro>\n"
                    )
                }
                OplMacro::Audio => {
                    let input = track(EssenceKind::Audio);
                    let channel = |handle: &str, symbol: &str| {
                        format!(
                            "        <arm:OutputAudioChannel>\n          <arm:Handle>{handle}</arm:Handle>\n          <arm:InputEntityList>\n            <arm:InputEntity>\n              <arm:Handle>{input}?MCATagSymbol={symbol}</arm:Handle>\n              <arm:Gain>0</arm:Gain>\n            </arm:InputEntity>\n          </arm:InputEntityList>\n        </arm:OutputAudioChannel>\n"
                        )
                    };
                    format!(
                        "    <Macro xsi:type=\"arm:AudioRoutingMixingMacroType\" xmlns:arm=\"{NS_103}\">\n      <Name>{name}</Name>\n      <arm:OutputEntityList>\n{}{}      </arm:OutputEntityList>\n    </Macro>\n",
                        channel("left", "chL"),
                        channel("right", "chR"),
                    )
                }
                OplMacro::Preset => format!(
                    "    <Macro xsi:type=\"PresetMacroType\">\n      <Name>{name}</Name>\n      <Preset>urn:imferno:preset:{name}</Preset>\n    </Macro>\n"
                ),
            };
            macros.push_str(&body);
        }
        let aliases = match &image {
            Some(h) => format!(
                "  <AliasList>\n    <Alias handle=\"{h}\">MainImage</Alias>\n  </AliasList>\n"
            ),
            None => "  <AliasList/>\n".to_string(),
        };
        format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<OutputProfileList xmlns=\"{OPL_NS}\" xmlns:xsi=\"{XSI_NS}\">\n  <Id>{}</Id>\n  <Annotation>{}</Annotation>\n  <IssueDate>{}</IssueDate>\n  <Issuer>imferno</Issuer>\n  <Creator>imferno-builder</Creator>\n  <CompositionPlaylistId>{}</CompositionPlaylistId>\n{aliases}  <MacroList>\n{macros}  </MacroList>\n</OutputProfileList>\n",
            urn(self.opl_id(n)),
            esc(&self.annotation()),
            self.date().xml(),
            urn(self.cpl_id_of(cpl)),
        )
    }

    /// The bytes of the sidecar asset of `role`.
    pub fn sidecar_bytes(&self, role: &str) -> Vec<u8> {
        format!("Sidecar asset {role} of {}.\n", self.annotation()).into_bytes()
    }

    /// The asset Id of the sidecar asset of `role` (see the module).
    pub fn sidecar_id(&self, role: &str) -> Uuid {
        match self.pkl_core() {
            Core::V2013 => self.package_id(&format!("sidecar/{role}")),
            Core::V2016 | Core::V2020 => type5_asset_id(&self.sidecar_bytes(role)),
        }
    }

    /// Sidecar Composition Map `n` of `spec`.
    pub fn scm_xml(&self, n: usize, spec: &ScmSpec) -> String {
        let cpl_count = self.cpl_specs().len();
        let mut assets = String::new();
        for s in &spec.sidecars {
            let cpls: Vec<usize> = if s.cpls.is_empty() {
                (0..cpl_count).collect()
            } else {
                s.cpls.clone()
            };
            let ids: String = cpls
                .iter()
                .map(|c| format!("        <CPLId>{}</CPLId>\n", urn(self.cpl_id_of(*c))))
                .collect();
            assets.push_str(&format!(
                "    <SidecarAsset>\n      <Id>{}</Id>\n      <AssociatedCPLList>\n{ids}      </AssociatedCPLList>\n    </SidecarAsset>\n",
                urn(self.sidecar_id(&s.role))
            ));
        }
        format!(
            "<?xml version=\"1.0\" encoding=\"UTF-8\"?>\n<SidecarCompositionMap xmlns=\"{SCM_NS}\">\n  <Id>{}</Id>\n  <Properties>\n    <Annotation>{}</Annotation>\n    <IssueDate>{}</IssueDate>\n    <Issuer>imferno</Issuer>\n  </Properties>\n  <SidecarAssetList>\n{assets}  </SidecarAssetList>\n</SidecarCompositionMap>\n",
            urn(self.scm_id(n)),
            esc(&self.annotation()),
            self.date().xml(),
        )
    }

    /// The OPLs, sidecar assets and SCMs of the package, with their edits:
    /// asset Id, file name, bytes, media type.
    pub fn opl_scm_assets(&self) -> Vec<(Uuid, String, Vec<u8>, String)> {
        let mut out = Vec::new();
        for (n, o) in self.opls.iter().enumerate() {
            let xml = xml_edit::apply_all(&self.opl_xml(n, o), Doc::Opl(n), &self.xml_edits);
            out.push((
                self.opl_id(n),
                self.opl_file_name(n),
                xml.into_bytes(),
                "text/xml".to_string(),
            ));
        }
        for (n, s) in self.scms.iter().enumerate() {
            for sc in &s.sidecars {
                out.push((
                    self.sidecar_id(&sc.role),
                    format!("SIDECAR_{}.txt", sc.role),
                    self.sidecar_bytes(&sc.role),
                    "text/plain".to_string(),
                ));
            }
            let xml = xml_edit::apply_all(&self.scm_xml(n, s), Doc::Scm(n), &self.xml_edits);
            let id = match self.pkl_core() {
                Core::V2016 => type5_asset_id(xml.as_bytes()),
                Core::V2013 | Core::V2020 => self.scm_id(n),
            };
            out.push((
                id,
                self.scm_file_name(n),
                xml.into_bytes(),
                "text/xml".to_string(),
            ));
        }
        out
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    /// RFC 4122 Appendix B: the Type 5 UUID of "www.example.com" in the
    /// DNS namespace (the corrected example of the errata).
    #[test]
    fn type5_of_rfc_example() {
        let dns = uuid::uuid!("6ba7b810-9dad-11d1-80b4-00c04fd430c8");
        assert_eq!(
            type5(dns, b"www.example.com").to_string(),
            "2ed6657d-e927-568b-95e1-2665a8aea6a2"
        );
    }
}
