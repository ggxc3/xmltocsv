//! Uložené profily: jeden JSON súbor na profil v priečinku aplikácie.

use std::path::{Path, PathBuf};
use std::time::{SystemTime, UNIX_EPOCH};

use crate::error::{Error, Result};
use crate::profile::{self, BUILTIN_ID, Profile};

pub struct ProfileStore {
    dir: PathBuf,
}

impl ProfileStore {
    /// Profily v priečinku `dir`. Priečinok sa vytvorí až pri prvom uložení.
    pub fn new(dir: impl Into<PathBuf>) -> Self {
        Self { dir: dir.into() }
    }

    /// Vstavaný profil a za ním uložené profily podľa abecedy.
    pub fn list(&self) -> Result<Vec<Profile>> {
        let mut list = Vec::new();
        let entries = match std::fs::read_dir(&self.dir) {
            Ok(entries) => Some(entries),
            Err(e) if e.kind() == std::io::ErrorKind::NotFound => None,
            Err(e) => return Err(Error::ListProfiles(e)),
        };
        for entry in entries.into_iter().flatten() {
            let path = entry.map_err(Error::ListProfiles)?.path();
            if path.extension().is_some_and(|e| e == "json") {
                // Poškodený súbor profilu len preskočíme, aby nezablokoval aplikáciu.
                if let Ok(mut p) =
                    std::fs::read_to_string(&path).map_err(Error::ReadFile).and_then(|t| Profile::from_json(&t))
                {
                    p.builtin = false;
                    list.push(p);
                }
            }
        }
        list.sort_by_key(|p| p.name.to_lowercase());
        list.insert(0, profile::builtin());
        Ok(list)
    }

    /// Uloží profil. Vstavaný profil sa nikdy neprepíše – uloží sa ako nový,
    /// a ak má stále pôvodný názov, dostane príponu „(upravený)“.
    pub fn save(&self, mut profile: Profile) -> Result<Profile> {
        profile.validate()?;
        if profile.builtin && profile.name.trim() == profile::builtin().name {
            profile.name = format!("{} (upravený)", profile.name.trim());
        }
        if profile.builtin || profile.id.is_empty() || profile.id == BUILTIN_ID {
            profile.id = new_id();
        }
        profile.builtin = false;
        self.write(&profile)?;
        Ok(profile)
    }

    pub fn delete(&self, id: &str) -> Result<()> {
        if id == BUILTIN_ID {
            return Err(Error::DeleteBuiltin);
        }
        std::fs::remove_file(self.file(id)?).map_err(Error::DeleteProfile)
    }

    /// Načíta profil zo súboru a uloží ho ako nový.
    pub fn import(&self, path: &Path) -> Result<Profile> {
        let text = std::fs::read_to_string(path).map_err(Error::ReadFile)?;
        let mut p = Profile::from_json(&text)?;
        p.id = new_id();
        p.builtin = false;
        self.write(&p)?;
        Ok(p)
    }

    pub fn export(profile: &Profile, path: &Path) -> Result<()> {
        profile.validate()?;
        let mut p = profile.clone();
        p.builtin = false;
        std::fs::write(path, p.to_json()).map_err(Error::ExportProfile)
    }

    fn write(&self, p: &Profile) -> Result<()> {
        std::fs::create_dir_all(&self.dir).map_err(Error::ProfilesDir)?;
        std::fs::write(self.file(&p.id)?, p.to_json()).map_err(Error::SaveProfile)
    }

    fn file(&self, id: &str) -> Result<PathBuf> {
        if id.is_empty() || !id.chars().all(|c| c.is_ascii_alphanumeric() || c == '-') {
            return Err(Error::InvalidProfileId);
        }
        Ok(self.dir.join(format!("{id}.json")))
    }
}

fn new_id() -> String {
    let ms = SystemTime::now().duration_since(UNIX_EPOCH).map(|d| d.as_millis()).unwrap_or(0);
    format!("p-{ms}")
}

#[cfg(test)]
mod tests {
    use super::*;

    struct TempDir(PathBuf);
    impl TempDir {
        fn new(name: &str) -> Self {
            let dir = std::env::temp_dir().join(format!("xmltocsv-{name}-{}", std::process::id()));
            let _ = std::fs::remove_dir_all(&dir);
            Self(dir)
        }
    }
    impl Drop for TempDir {
        fn drop(&mut self) {
            let _ = std::fs::remove_dir_all(&self.0);
        }
    }

    #[test]
    fn builtin_is_saved_as_renamed_copy() {
        let tmp = TempDir::new("store-save");
        let store = ProfileStore::new(&tmp.0);
        let saved = store.save(profile::builtin()).unwrap();
        assert_ne!(saved.id, BUILTIN_ID);
        assert!(!saved.builtin);
        assert_eq!(saved.name, "MPX (upravený)");

        let list = store.list().unwrap();
        assert_eq!(list.len(), 2);
        assert!(list[0].builtin);
        assert_eq!(list[1], saved);

        store.delete(&saved.id).unwrap();
        assert_eq!(store.list().unwrap().len(), 1);
        assert!(matches!(store.delete(BUILTIN_ID), Err(Error::DeleteBuiltin)));
    }

    #[test]
    fn export_then_import_creates_new_profile() {
        let tmp = TempDir::new("store-import");
        let store = ProfileStore::new(tmp.0.join("profiles"));
        std::fs::create_dir_all(&tmp.0).unwrap();
        let file = tmp.0.join("export.json");
        ProfileStore::export(&profile::builtin(), &file).unwrap();
        let imported = store.import(&file).unwrap();
        assert!(imported.id.starts_with("p-"));
        assert_eq!(imported.name, "MPX");
        assert_eq!(imported.columns, profile::builtin().columns);
    }

    #[test]
    fn skips_corrupt_profiles_and_rejects_bad_ids() {
        let tmp = TempDir::new("store-corrupt");
        let store = ProfileStore::new(&tmp.0);
        assert_eq!(store.list().unwrap().len(), 1, "chýbajúci priečinok = iba vstavaný profil");
        std::fs::create_dir_all(&tmp.0).unwrap();
        std::fs::write(tmp.0.join("broken.json"), "{").unwrap();
        assert_eq!(store.list().unwrap().len(), 1);
        assert!(matches!(store.delete("../x"), Err(Error::InvalidProfileId)));
    }
}
