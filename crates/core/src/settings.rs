//! Drobné používateľské nastavenia, ktoré si aplikácia pamätá medzi spusteniami.

use std::collections::{BTreeMap, BTreeSet};
use std::path::{Path, PathBuf};

use serde::{Deserialize, Serialize};

use crate::error::{Error, Result};
use crate::profile::BUILTIN_ID;

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Settings {
    /// ID naposledy zvoleného profilu.
    pub profile: String,
    /// Veličiny, ktoré používateľ pri danom profile odmietol pridať.
    /// Používa sa pre vstavaný profil, ktorý sa nedá upraviť.
    pub dismissed_tags: BTreeMap<String, BTreeSet<String>>,
}

impl Default for Settings {
    fn default() -> Self {
        Self { profile: BUILTIN_ID.into(), dismissed_tags: BTreeMap::new() }
    }
}

impl Settings {
    /// Načíta nastavenia; chýbajúci alebo poškodený súbor znamená predvolené.
    pub fn load(path: &Path) -> Self {
        std::fs::read_to_string(path).ok().and_then(|t| serde_json::from_str(&t).ok()).unwrap_or_default()
    }

    pub fn save(&self, path: &Path) -> Result<()> {
        if let Some(dir) = path.parent() {
            std::fs::create_dir_all(dir).map_err(Error::SaveSettings)?;
        }
        let json = serde_json::to_string_pretty(self).expect("nastavenia sa dajú vždy serializovať");
        std::fs::write(path, json).map_err(Error::SaveSettings)
    }

    pub fn dismissed(&self, profile_id: &str) -> impl Iterator<Item = &str> {
        self.dismissed_tags.get(profile_id).into_iter().flatten().map(String::as_str)
    }

    pub fn dismiss(&mut self, profile_id: &str, tags: impl IntoIterator<Item = String>) {
        self.dismissed_tags.entry(profile_id.to_string()).or_default().extend(tags);
    }
}

/// Umiestnenie súborov aplikácie.
#[derive(Debug, Clone)]
pub struct DataDir(PathBuf);

impl DataDir {
    pub fn new(root: impl Into<PathBuf>) -> Self {
        Self(root.into())
    }

    pub fn profiles(&self) -> PathBuf {
        self.0.join("profiles")
    }

    pub fn settings(&self) -> PathBuf {
        self.0.join("settings.json")
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn roundtrip_and_defaults() {
        let path = std::env::temp_dir().join(format!("xmltocsv-settings-{}.json", std::process::id()));
        assert_eq!(Settings::load(&path), Settings::default());
        let mut s = Settings::default();
        s.dismiss("mpx", ["OFFSET".to_string()]);
        s.save(&path).unwrap();
        let loaded = Settings::load(&path);
        assert_eq!(loaded.dismissed("mpx").collect::<Vec<_>>(), ["OFFSET"]);
        std::fs::remove_file(path).unwrap();
    }
}
