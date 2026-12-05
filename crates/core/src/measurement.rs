use std::collections::{BTreeMap, HashMap};
use std::path::Path;

use crate::error::{Error, Result};

/// Jeden merací bod (`<CPOINT>`) z XML.
#[derive(Debug, Clone)]
pub struct Point {
    pub date: String,
    pub time: String,
    pub measures: HashMap<String, String>,
}

/// Obsah jedného XML súboru z PROMAX RANGER Neo.
#[derive(Debug, Clone)]
pub struct Measurement {
    pub points: Vec<Point>,
    /// Všetky veličiny nájdené v XML a ich jednotky (zoradené podľa názvu).
    pub tags: BTreeMap<String, String>,
}

/// Veličina z XML a jej jednotka.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct TagInfo {
    pub tag: String,
    pub units: String,
}

impl Measurement {
    pub fn read(path: &Path) -> Result<Self> {
        let bytes = std::fs::read(path).map_err(Error::ReadFile)?;
        Self::parse(&String::from_utf8_lossy(&bytes))
    }

    pub fn parse(text: &str) -> Result<Self> {
        let doc = roxmltree::Document::parse(text)?;
        let mut points = Vec::new();
        let mut tags = BTreeMap::new();

        for cp in doc.root_element().children().filter(|n| n.has_tag_name("CPOINT")) {
            let mut measures = HashMap::new();
            if let Some(ms) = cp.children().find(|n| n.has_tag_name("MEASURES")) {
                for m in ms.children().filter(|n| n.is_element()) {
                    let tag = m.tag_name().name().to_string();
                    if let Some(v) = m.attribute("value") {
                        measures.insert(tag.clone(), v.to_string());
                    }
                    tags.entry(tag).or_insert_with(|| m.attribute("units").unwrap_or("").to_string());
                }
            }
            points.push(Point {
                date: cp.attribute("date").unwrap_or("").to_string(),
                time: cp.attribute("time").unwrap_or("").to_string(),
                measures,
            });
        }

        if points.is_empty() {
            return Err(Error::NoPoints);
        }
        Ok(Measurement { points, tags })
    }

    pub fn tag_infos(&self) -> impl Iterator<Item = TagInfo> + '_ {
        self.tags.iter().map(|(tag, units)| TagInfo { tag: tag.clone(), units: units.clone() })
    }
}
