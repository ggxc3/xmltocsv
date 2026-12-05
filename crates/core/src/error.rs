use std::io;

/// Chyby jadra. Texty sa zobrazujú priamo používateľovi, preto sú po slovensky.
#[derive(Debug, thiserror::Error)]
pub enum Error {
    #[error("Súbor sa nedá načítať: {0}")]
    ReadFile(#[source] io::Error),
    #[error("Neplatné XML: {0}")]
    InvalidXml(#[from] roxmltree::Error),
    #[error("V XML sa nenašli žiadne meracie body (CPOINT).")]
    NoPoints,
    #[error("CSV sa nedá vytvoriť: {0}")]
    Csv(#[from] csv::Error),
    #[error("CSV sa nedá zapísať (nie je otvorené v Exceli?): {0}")]
    WriteCsv(#[source] io::Error),

    #[error(transparent)]
    InvalidProfile(#[from] ProfileError),
    #[error("Neplatný súbor profilu: {0}")]
    ProfileFormat(#[source] serde_json::Error),
    #[error("Neplatné ID profilu.")]
    InvalidProfileId,
    #[error("Priečinok s profilmi sa nedá vytvoriť: {0}")]
    ProfilesDir(#[source] io::Error),
    #[error("Profily sa nedajú načítať: {0}")]
    ListProfiles(#[source] io::Error),
    #[error("Profil sa nedá uložiť: {0}")]
    SaveProfile(#[source] io::Error),
    #[error("Vstavaný profil sa nedá zmazať.")]
    DeleteBuiltin,
    #[error("Profil sa nedá zmazať: {0}")]
    DeleteProfile(#[source] io::Error),
    #[error("Profil sa nedá exportovať: {0}")]
    ExportProfile(#[source] io::Error),

    #[error("Nastavenia sa nedajú uložiť: {0}")]
    SaveSettings(#[source] io::Error),
}

/// Dôvod, prečo profil nie je použiteľný.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ProfileError {
    #[error("Profil musí mať názov.")]
    MissingName,
    #[error("Profil musí mať aspoň jeden stĺpec.")]
    NoColumns,
    #[error("Názov výstupného súboru nesmie byť prázdny.")]
    MissingFileName,
    #[error("Stĺpec č. {0} nemá názov.")]
    UnnamedColumn(usize),
    #[error("Stĺpec „{0}“ nemá zvolenú veličinu.")]
    MissingTag(String),
    #[error("Stĺpec „{0}“ má neplatný prevod.")]
    InvalidTransform(String),
}

pub type Result<T, E = Error> = std::result::Result<T, E>;
