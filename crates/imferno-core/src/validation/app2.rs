//! Application #2 — SMPTE ST 2067-20, one validator per edition.
//!
//! | Edition | ApplicationIdentification (CPL, §7.1 Table 14)  | Validator     |
//! |---------|-------------------------------------------------|---------------|
//! | 2013    | `http://www.smpte-ra.org/schemas/2067-20/2013`  | [`App2_2013`] |
//! | 2016    | `http://www.smpte-ra.org/schemas/2067-20/2016`  | [`App2_2016`] |
//!
//! Findings are reported per rule of [`crate::catalogue::st2067_20`]. The
//! descriptor, homogeneity and segment checks are the App #2E check code
//! (see [`super::App2E`]), which App #2E 2014 and 2016 also run for the
//! ST 2067-20 edition they incorporate (ST 2067-21:2014/2016 §4.1).

use super::app2e::{application_identification_includes, App2E};
use super::ConstraintsValidator;
use crate::catalogue::st2067_20;
use crate::cpl::{CodingEquations, ColorPrimaries, CompositionPlaylist, TransferCharacteristic};
use crate::diagnostics::{Location, ValidationIssue};

/// A published edition of SMPTE ST 2067-20.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Hash)]
pub enum App2Edition {
    /// ST 2067-20:2013.
    V2013,
    /// ST 2067-20:2016.
    V2016,
}

impl App2Edition {
    /// Every edition, oldest first.
    pub const ALL: &'static [Self] = &[Self::V2013, Self::V2016];

    /// Human-readable edition name.
    pub fn name(&self) -> &'static str {
        match self {
            Self::V2013 => "ST 2067-20:2013",
            Self::V2016 => "ST 2067-20:2016",
        }
    }

    /// The value §7.1 Table 14 requires ApplicationIdentification to include.
    pub fn application_identification_uri(&self) -> &'static str {
        match self {
            Self::V2013 => "http://www.smpte-ra.org/schemas/2067-20/2013",
            Self::V2016 => "http://www.smpte-ra.org/schemas/2067-20/2016",
        }
    }

    /// The edition whose ApplicationIdentification value is `uri`.
    pub fn from_application_identification(uri: &str) -> Option<Self> {
        Self::ALL
            .iter()
            .copied()
            .find(|e| e.application_identification_uri() == uri)
    }
}

/// The Application #2 checks of one edition.
pub struct App2 {
    edition: App2Edition,
}

impl App2 {
    /// A validator for `edition`.
    pub fn new(edition: App2Edition) -> Self {
        Self { edition }
    }

    /// Run every check of the edition.
    pub fn validate(&self, cpl: &CompositionPlaylist) -> Vec<ValidationIssue> {
        let mut issues = Vec::new();
        self.validate_application_identification(cpl, &mut issues);
        App2E::applying_st2067_20(self.edition, true).validate_st2067_20(cpl, &mut issues);
        self.validate_colorimetry_items(cpl, &mut issues);
        issues
    }

    /// §7.1: ApplicationIdentification shall include the edition's value.
    fn validate_application_identification(
        &self,
        cpl: &CompositionPlaylist,
        issues: &mut Vec<ValidationIssue>,
    ) {
        let uri = self.edition.application_identification_uri();
        let name = self.edition.name();
        let app_id = cpl
            .extension_properties
            .as_ref()
            .and_then(|ext| ext.application_identification.as_deref());
        let issue = match app_id {
            None => ValidationIssue::from_rule(
                &st2067_20::ApplicationIdentification,
                self.edition,
                format!("The CPL does not declare {name} in its ApplicationIdentification."),
            )
            .with_detail(format!(
                "ApplicationIdentification is absent; {name} requires it to include '{uri}'"
            )),
            Some(app_id) if !application_identification_includes(app_id, uri) => {
                ValidationIssue::from_rule(
                    &st2067_20::AppIdMismatch,
                    self.edition,
                    format!("The ApplicationIdentification does not include {name}."),
                )
                .with_detail(format!(
                    "ApplicationIdentification '{app_id}' does not include the {name} value '{uri}'"
                ))
            }
            Some(_) => return,
        };
        issues.push(issue.with_location(Location::new().with_cpl(cpl.id)));
    }

    /// §6.1.2.1.5–6.1.2.1.7: Table 2 limits the colorimetry to COLOR.1,
    /// COLOR.2 and COLOR.3, which all use the BT.709 Transfer
    /// Characteristic, and the 170M (COLOR.2), BT.470 PAL (COLOR.1) or
    /// BT.709 (COLOR.3) Color Primaries; Y'C'BC'R uses the BT.601 Coding
    /// Equations with COLOR.1/2 and BT.709 with COLOR.3 (they are ignored
    /// for R'G'B'). Absent items are reported by the Table 7 rules.
    fn validate_colorimetry_items(
        &self,
        cpl: &CompositionPlaylist,
        issues: &mut Vec<ValidationIssue>,
    ) {
        let Some(edl) = &cpl.essence_descriptor_list else {
            return;
        };
        for ed in &edl.essence_descriptors {
            let (kind, cp, tc, ce) = if let Some(ref rgba) = ed.rgba_descriptor {
                (
                    "RGBADescriptor",
                    rgba.color_primaries.as_ref(),
                    rgba.transfer_characteristic.as_ref(),
                    None,
                )
            } else if let Some(ref cdci) = ed.cdci_descriptor {
                (
                    "CDCIDescriptor",
                    cdci.color_primaries.as_ref(),
                    cdci.transfer_characteristic.as_ref(),
                    cdci.coding_equations.as_ref(),
                )
            } else {
                continue;
            };
            let loc = Location::new().with_cpl(cpl.id).with_path(format!(
                "CompositionPlaylist/EssenceDescriptorList/EssenceDescriptor[Id={}]/{}",
                ed.id, kind
            ));
            let mut push = |rule, message: String, detail: String| {
                issues.push(
                    ValidationIssue::from_rule(rule, self.edition, message)
                        .with_suggestion(
                            "Use the COLOR.1, COLOR.2 or COLOR.3 values of ST 2067-20, or declare an application that allows this colorimetry.",
                        )
                        .with_detail(detail)
                        .with_location(loc.clone()),
                );
            };

            if let Some(tc) = tc.filter(|tc| **tc != TransferCharacteristic::Bt709) {
                push(
                    &st2067_20::TransferCharacteristic,
                    "The image transfer characteristic is not BT.709, which Application #2 requires.".into(),
                    format!(
                        "TransferCharacteristic={tc}; COLOR.1, COLOR.2 and COLOR.3 use \
                         06.0E.2B.34.04.01.01.01.04.01.01.01.01.02.00.00 (ITU-R BT.709)"
                    ),
                );
            }
            let system = match cp {
                Some(ColorPrimaries::Bt601_625) => Some(("COLOR.1", CodingEquations::Bt601)),
                Some(ColorPrimaries::Bt601_525) => Some(("COLOR.2", CodingEquations::Bt601)),
                Some(ColorPrimaries::Bt709) => Some(("COLOR.3", CodingEquations::Bt709)),
                _ => None,
            };
            if let (Some(cp), None) = (cp, &system) {
                push(
                    &st2067_20::ColorPrimaries,
                    "The image color primaries are none of the ones Application #2 allows.".into(),
                    format!(
                        "ColorPrimaries={cp}; Application #2 uses SMPTE 170M (COLOR.2), \
                         ITU-R BT.470 PAL (COLOR.1) or ITU-R BT.709 (COLOR.3)"
                    ),
                );
            }
            let Some(ce) = ce else {
                continue;
            };
            let mismatch = match &system {
                Some((_, required)) => *ce != *required,
                None => !matches!(ce, CodingEquations::Bt601 | CodingEquations::Bt709),
            };
            if mismatch {
                push(
                    &st2067_20::CodingEquations,
                    "The image coding equations do not match its colorimetry.".into(),
                    match &system {
                        Some((name, required)) => format!(
                            "CodingEquations={ce}; {name} uses the {required} coding equations"
                        ),
                        None => format!(
                            "CodingEquations={ce}; Application #2 uses the ITU BT-601 \
                             (COLOR.1, COLOR.2) or ITU BT-709 (COLOR.3) coding equations"
                        ),
                    },
                );
            }
        }
    }
}

macro_rules! app2_validator {
    ($(#[$meta:meta])* $name:ident, $edition:expr, $spec_id:literal) => {
        $(#[$meta])*
        pub struct $name;

        impl ConstraintsValidator for $name {
            fn spec_id(&self) -> &str {
                $spec_id
            }

            fn validate_cpl(&self, cpl: &CompositionPlaylist) -> Vec<ValidationIssue> {
                App2::new($edition).validate(cpl)
            }
        }
    };
}

app2_validator!(
    /// ST 2067-20:2013 Application #2 validator.
    App2_2013,
    App2Edition::V2013,
    "ST 2067-20:2013 (App2)"
);
app2_validator!(
    /// ST 2067-20:2016 Application #2 validator.
    App2_2016,
    App2Edition::V2016,
    "ST 2067-20:2016 (App2)"
);
