//! The editions a package is written for: the Core Constraints (ST 2067-2)
//! and the Application (ST 2067-20 App #2, ST 2067-21 App #2E).

/// ST 2067-2 Core Constraints edition.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Core {
    V2013,
    V2016,
    V2020,
}

impl Core {
    /// Namespace of the Core Constraints elements in the CPL (sequences,
    /// ApplicationIdentification).
    pub fn namespace(self) -> &'static str {
        match self {
            Core::V2013 => "http://www.smpte-ra.org/schemas/2067-2/2013",
            Core::V2016 => "http://www.smpte-ra.org/schemas/2067-2/2016",
            Core::V2020 => "http://www.smpte-ra.org/ns/2067-2/2020",
        }
    }

    /// The ST 2067-3 CPL namespace the edition uses: ST 2067-2:2013
    /// references ST 2067-3:2013, the 2016 and 2020 editions ST 2067-3:2016.
    pub fn cpl_namespace(self) -> &'static str {
        match self {
            Core::V2013 => "http://www.smpte-ra.org/schemas/2067-3/2013",
            Core::V2016 | Core::V2020 => "http://www.smpte-ra.org/schemas/2067-3/2016",
        }
    }

    /// Packing List namespace: ST 429-8 for 2013, the ST 2067-2:2016
    /// Annex form from 2016 on.
    pub fn pkl_namespace(self) -> &'static str {
        match self {
            Core::V2013 => "http://www.smpte-ra.org/schemas/429-8/2007/PKL",
            Core::V2016 | Core::V2020 => "http://www.smpte-ra.org/schemas/2067-2/2016/PKL",
        }
    }
}

/// ST 2067-20 (Application #2) edition.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum App2 {
    V2013,
    V2016,
}

/// ST 2067-21 (Application #2E) edition.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum App2E {
    V2014,
    V2016,
    V2020,
    V2023,
    V2026,
}

/// The Application a package is written for.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum App {
    App2(App2),
    App2E(App2E),
    /// ST 2067-50:2018 Application #5 (ACES), which references ST
    /// 2067-2:2016 (§3).
    App5,
}

impl App {
    /// The Core Constraints edition the Application edition references.
    pub fn core(self) -> Core {
        match self {
            App::App2(App2::V2013) | App::App2E(App2E::V2014) => Core::V2013,
            App::App2(App2::V2016) | App::App2E(App2E::V2016) | App::App5 => Core::V2016,
            App::App2E(App2E::V2020 | App2E::V2023 | App2E::V2026) => Core::V2020,
        }
    }

    /// The ApplicationIdentification value of the edition.
    pub fn application_identification(self) -> &'static str {
        match self {
            App::App2(App2::V2013) => "http://www.smpte-ra.org/schemas/2067-20/2013",
            App::App2(App2::V2016) => "http://www.smpte-ra.org/schemas/2067-20/2016",
            App::App2E(App2E::V2014) => "http://www.smpte-ra.org/schemas/2067-21/2014",
            App::App2E(App2E::V2016) => "http://www.smpte-ra.org/schemas/2067-21/2016",
            App::App2E(App2E::V2020) => "http://www.smpte-ra.org/ns/2067-21/2020",
            App::App2E(App2E::V2023) => "http://www.smpte-ra.org/ns/2067-21/2021",
            App::App2E(App2E::V2026) => "http://www.smpte-ra.org/ns/2067-21/5ED",
            // ST 2067-50:2018 §9.1 Table 15.
            App::App5 => "http://www.smpte-ra.org/ns/2067-50/2017",
        }
    }

    /// Whether the edition admits the IMF JPEG 2000 profiles (ST 2067-21:2020
    /// on); earlier editions use the Broadcast Contribution profiles.
    pub fn imf_j2k_profiles(self) -> bool {
        matches!(self, App::App2E(App2E::V2020 | App2E::V2023 | App2E::V2026))
    }
}
