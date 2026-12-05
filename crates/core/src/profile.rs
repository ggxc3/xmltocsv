use serde::{Deserialize, Serialize};

use crate::error::{Error, ProfileError};
use crate::known_tags;

pub const BUILTIN_ID: &str = "mpx";
const BUILTIN_JSON: &str = include_str!("../profiles/mpx.json");

/// Kompletný popis, ako sa z XML vytvorí CSV.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Profile {
    #[serde(default)]
    pub id: String,
    pub name: String,
    /// Vstavaný profil sa nedá prepísať ani zmazať.
    #[serde(default)]
    pub builtin: bool,
    /// Koľko prvých meracích bodov (CPOINT) preskočiť.
    #[serde(default)]
    pub skip: usize,
    /// Vzor názvu výstupného súboru, `{nazov}` = názov XML bez prípony.
    pub file_name: String,
    pub columns: Vec<Column>,
    /// Veličiny z XML, ktoré sa zámerne nezapisujú (neukazujú sa ako „nové“).
    #[serde(default)]
    pub ignored_tags: Vec<String>,
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Column {
    pub name: String,
    #[serde(default)]
    pub unit: String,
    pub source: Source,
    /// hodnota = pôvodná × multiply + offset
    #[serde(default = "one", skip_serializing_if = "is_one")]
    pub multiply: f64,
    #[serde(default, skip_serializing_if = "is_zero")]
    pub offset: f64,
    /// Zapísať ako tri stĺpce `(Min)`, `(Average)`, `(Max)`.
    #[serde(default)]
    pub triple: bool,
}

#[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "camelCase")]
pub enum Source {
    Date,
    Time,
    Measure { tag: String },
    Constant { value: String },
}

fn one() -> f64 {
    1.0
}

fn is_one(v: &f64) -> bool {
    *v == 1.0
}

fn is_zero(v: &f64) -> bool {
    *v == 0.0
}

pub fn builtin() -> Profile {
    let mut p: Profile = serde_json::from_str(BUILTIN_JSON).expect("profiles/mpx.json je neplatný");
    p.id = BUILTIN_ID.into();
    p.builtin = true;
    p
}

impl Profile {
    /// Načíta a overí profil zo JSON textu (súbor profilu alebo import).
    pub fn from_json(text: &str) -> Result<Self, Error> {
        let p: Profile = serde_json::from_str(text).map_err(Error::ProfileFormat)?;
        p.validate()?;
        Ok(p)
    }

    pub fn to_json(&self) -> String {
        serde_json::to_string_pretty(self).expect("profil sa dá vždy serializovať")
    }

    pub fn validate(&self) -> Result<(), ProfileError> {
        if self.name.trim().is_empty() {
            return Err(ProfileError::MissingName);
        }
        if self.columns.is_empty() {
            return Err(ProfileError::NoColumns);
        }
        if self.file_name.trim().is_empty() {
            return Err(ProfileError::MissingFileName);
        }
        for (i, c) in self.columns.iter().enumerate() {
            if c.name.trim().is_empty() {
                return Err(ProfileError::UnnamedColumn(i + 1));
            }
            if let Source::Measure { tag } = &c.source
                && tag.trim().is_empty()
            {
                return Err(ProfileError::MissingTag(c.name.clone()));
            }
            if !c.multiply.is_finite() || !c.offset.is_finite() {
                return Err(ProfileError::InvalidTransform(c.name.clone()));
            }
        }
        Ok(())
    }

    pub fn used_tags(&self) -> impl Iterator<Item = &str> {
        self.columns.iter().filter_map(|c| match &c.source {
            Source::Measure { tag } => Some(tag.as_str()),
            _ => None,
        })
    }

    /// Vloží nové stĺpce pred GPS stĺpce, ak ich profil má, inak na koniec.
    pub fn insert_before_gps(&mut self, columns: impl IntoIterator<Item = Column>) {
        let at = self.columns.iter().position(|c| c.name.starts_with("GPS")).unwrap_or(self.columns.len());
        self.columns.splice(at..at, columns);
    }

    pub fn move_column_up(&mut self, i: usize) {
        if i > 0 && i < self.columns.len() {
            self.columns.swap(i - 1, i);
        }
    }

    pub fn move_column_down(&mut self, i: usize) {
        if i + 1 < self.columns.len() {
            self.columns.swap(i, i + 1);
        }
    }
}

/// Druh zdroja stĺpca tak, ako sa vyberá v editore.
#[derive(Debug, Clone, PartialEq, Eq, Hash)]
pub enum SourceKind {
    Date,
    Time,
    Constant,
    Measure(String),
}

impl Source {
    pub fn kind(&self) -> SourceKind {
        match self {
            Source::Date => SourceKind::Date,
            Source::Time => SourceKind::Time,
            Source::Constant { .. } => SourceKind::Constant,
            Source::Measure { tag } => SourceKind::Measure(tag.clone()),
        }
    }
}

impl Column {
    /// Prázdny stĺpec, ktorý pridá tlačidlo „+ Pridať stĺpec“.
    pub fn blank() -> Self {
        Column {
            name: String::new(),
            unit: String::new(),
            source: Source::Constant { value: String::new() },
            multiply: 1.0,
            offset: 0.0,
            triple: true,
        }
    }

    /// Stĺpec pre veličinu z XML, s čitateľným názvom.
    pub fn measure(tag: &str, units: &str) -> Self {
        Column {
            name: known_tags::label(tag).to_string(),
            unit: units.to_string(),
            source: Source::Measure { tag: tag.to_string() },
            ..Column::blank()
        }
    }

    /// Zmení zdroj stĺpca. Názov a jednotku predvyplní, ak ich používateľ
    /// ešte nezmenil. `xml_units` sú jednotky veličiny z načítaného XML.
    pub fn set_source(&mut self, kind: SourceKind, xml_units: Option<&str>) {
        match kind {
            SourceKind::Measure(tag) => {
                let prev_label = match &self.source {
                    Source::Measure { tag } => known_tags::label(tag).to_string(),
                    _ => String::new(),
                };
                if self.name.is_empty() || self.name == prev_label {
                    self.name = known_tags::label(&tag).to_string();
                }
                if self.unit.is_empty() {
                    self.unit = xml_units
                        .map(str::to_string)
                        .or_else(|| known_tags::known(&tag).map(|k| k.units.to_string()))
                        .unwrap_or_default();
                }
                self.source = Source::Measure { tag };
            }
            SourceKind::Constant => self.source = Source::Constant { value: String::new() },
            SourceKind::Date | SourceKind::Time => {
                let is_date = kind == SourceKind::Date;
                self.source = if is_date { Source::Date } else { Source::Time };
                if self.name.is_empty() {
                    self.name = if is_date { "Dátum" } else { "Čas" }.into();
                }
                self.triple = false;
            }
        }
        if !matches!(self.source, Source::Measure { .. }) {
            self.multiply = 1.0;
            self.offset = 0.0;
        }
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn builtin_is_valid() {
        let p = builtin();
        assert!(p.builtin);
        assert_eq!(p.skip, 10);
        p.validate().unwrap();
    }

    #[test]
    fn json_roundtrip_keeps_defaults_out() {
        let p = builtin();
        let json = p.to_json();
        assert!(!json.contains("\"multiply\": 1.0,") && !json.contains("\"offset\": 0.0"));
        assert_eq!(Profile::from_json(&json).unwrap(), p);
    }

    #[test]
    fn inserts_new_columns_before_gps() {
        let mut p = builtin();
        let gps = p.columns.iter().position(|c| c.name == "GPS Longitude").unwrap();
        p.insert_before_gps([Column::measure("OFFSET", "kHz")]);
        assert_eq!(p.columns[gps].name, "RF Offset");
        assert_eq!(p.columns[gps + 1].name, "GPS Longitude");
        assert!(p.columns[gps].triple);
    }

    #[test]
    fn source_change_prefills_untouched_name_and_unit() {
        let mut c = Column::blank();
        c.set_source(SourceKind::Measure("LEVEL".into()), Some("dBµV"));
        assert_eq!((c.name.as_str(), c.unit.as_str()), ("Level", "dBµV"));

        // Názov zodpovedá pôvodnej veličine → prepíše sa, jednotka zostane.
        c.set_source(SourceKind::Measure("AMDEPTH".into()), None);
        assert_eq!((c.name.as_str(), c.unit.as_str()), ("AM Depth", "dBµV"));

        // Vlastný názov sa nemení.
        c.name = "Hĺbka".into();
        c.multiply = 2.0;
        c.set_source(SourceKind::Measure("LEVEL".into()), None);
        assert_eq!(c.name, "Hĺbka");

        c.set_source(SourceKind::Time, None);
        assert_eq!(c.source, Source::Time);
        assert!(!c.triple);
        assert_eq!(c.multiply, 1.0);
    }

    #[test]
    fn date_source_names_empty_column() {
        let mut c = Column::blank();
        c.set_source(SourceKind::Date, None);
        assert_eq!(c.name, "Dátum");
    }

    #[test]
    fn validation_messages() {
        let mut p = builtin();
        p.columns[2].multiply = f64::NAN;
        assert_eq!(p.validate().unwrap_err().to_string(), "Stĺpec „Level“ má neplatný prevod.");
        p.columns[2].multiply = 1.0;
        p.columns[0].name = " ".into();
        assert_eq!(p.validate().unwrap_err().to_string(), "Stĺpec č. 1 nemá názov.");
    }
}
