//! Veličiny, ktoré posiela RANGER Neo v režime FM. Používajú sa ako ponuka
//! v editore aj bez načítaného XML a ako čitateľné názvy stĺpcov.

pub struct KnownTag {
    pub tag: &'static str,
    pub label: &'static str,
    pub units: &'static str,
}

pub const KNOWN_TAGS: &[KnownTag] = &[
    KnownTag { tag: "LEVEL", label: "Level", units: "dBuV" },
    KnownTag { tag: "MODULATIONPOWER", label: "MPX Power", units: "dBr" },
    KnownTag { tag: "MPXFREQUENCYDEVIATION", label: "Deviation MPX", units: "kHz" },
    KnownTag { tag: "LFREQUENCYDEVIATION", label: "Deviation L", units: "kHz" },
    KnownTag { tag: "RFREQUENCYDEVIATION", label: "Deviation R", units: "kHz" },
    KnownTag { tag: "STEREOPILOTFREQUENCYDEVIATION", label: "Deviation Pilot", units: "kHz" },
    KnownTag { tag: "RDSFREQUENCYDEVIATION", label: "Deviation RDS", units: "kHz" },
    KnownTag { tag: "LPLUSRFREQUENCYDEVIATION", label: "Deviation L+R", units: "kHz" },
    KnownTag { tag: "LMINUSRFREQUENCYDEVIATION", label: "Deviation L-R", units: "kHz" },
    KnownTag { tag: "LAUDIOLEVEL", label: "Audio Level L", units: "kHz" },
    KnownTag { tag: "RAUDIOLEVEL", label: "Audio Level R", units: "kHz" },
    KnownTag { tag: "LPLUSRAUDIOLEVEL", label: "Audio Level L+R", units: "kHz" },
    KnownTag { tag: "LMINUSRAUDIOLEVEL", label: "Audio Level L-R", units: "kHz" },
    KnownTag { tag: "OFFSET", label: "RF Offset", units: "kHz" },
    KnownTag { tag: "RDSPHASE", label: "RDS Phase", units: "º" },
    KnownTag { tag: "AMDEPTH", label: "AM Depth", units: "%" },
];

pub fn known(tag: &str) -> Option<&'static KnownTag> {
    KNOWN_TAGS.iter().find(|k| k.tag == tag)
}

/// Čitateľný názov veličiny, alebo samotný tag, ak ho nepoznáme.
pub fn label(tag: &str) -> &str {
    known(tag).map_or(tag, |k| k.label)
}

/// Text položky v ponuke zdroja: `Level (LEVEL)`, pri neznámej veličine iba tag.
pub fn option_label(tag: &str) -> String {
    match known(tag) {
        Some(k) => format!("{} ({})", k.label, k.tag),
        None => tag.to_string(),
    }
}
