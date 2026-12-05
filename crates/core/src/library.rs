//! Profily a nastavenia spolu: zoznam profilov, zvolený profil a
//! odmietnuté veličiny. Všetky zmeny sa hneď zapíšu na disk.

use std::path::Path;

use crate::error::{Error, Result};
use crate::profile::{self, BUILTIN_ID, Profile};
use crate::settings::{DataDir, Settings};
use crate::store::ProfileStore;

pub struct Library {
    store: ProfileStore,
    settings: Settings,
    data: DataDir,
    profiles: Vec<Profile>,
}

impl Library {
    /// Načíta profily a nastavenia. Ak sa profily nedajú načítať, knižnica
    /// obsahuje iba vstavaný profil a chyba sa vráti na zobrazenie.
    pub fn load(data: DataDir) -> (Self, Option<Error>) {
        let mut library = Self {
            store: ProfileStore::new(data.profiles()),
            settings: Settings::load(&data.settings()),
            data,
            profiles: vec![profile::builtin()],
        };
        let error = library.reload().err();
        (library, error)
    }

    pub fn profiles(&self) -> &[Profile] {
        &self.profiles
    }

    pub fn get(&self, id: &str) -> Option<&Profile> {
        self.profiles.iter().find(|p| p.id == id)
    }

    /// Zvolený profil; ak už neexistuje, vstavaný.
    pub fn current(&self) -> &Profile {
        self.get(&self.settings.profile).unwrap_or(&self.profiles[0])
    }

    pub fn select(&mut self, id: &str) {
        let id = if self.get(id).is_some() { id } else { BUILTIN_ID };
        if self.settings.profile != id {
            self.settings.profile = id.to_string();
            // Zapamätanie voľby nie je kritické – chybu iba zapíšeme do logu.
            if let Err(e) = self.save_settings() {
                eprintln!("{e}");
            }
        }
    }

    /// Uloží profil (vstavaný ako nový) a zvolí ho.
    pub fn save(&mut self, draft: Profile) -> Result<Profile> {
        let saved = self.store.save(draft)?;
        self.reload()?;
        self.select(&saved.id);
        Ok(saved)
    }

    pub fn delete(&mut self, id: &str) -> Result<()> {
        self.store.delete(id)?;
        self.reload()?;
        self.select(BUILTIN_ID);
        Ok(())
    }

    /// Importuje profil zo súboru ako nový a zvolí ho.
    pub fn import(&mut self, path: &Path) -> Result<Profile> {
        let imported = self.store.import(path)?;
        self.reload()?;
        self.select(&imported.id);
        Ok(imported)
    }

    /// Veličiny, ktoré sa pri aktuálnom profile už nemajú ponúkať na pridanie.
    /// Vstavaný profil sa nedá zmeniť, preto sa zapamätajú v nastaveniach.
    pub fn ignore_tags(&mut self, tags: Vec<String>) -> Result<()> {
        let current = self.current().clone();
        if current.builtin {
            self.settings.dismiss(&current.id, tags);
            self.save_settings()
        } else {
            let mut p = current;
            p.ignored_tags.extend(tags);
            self.store.save(p)?;
            self.reload()
        }
    }

    pub fn is_dismissed(&self, profile_id: &str, tag: &str) -> bool {
        self.settings.dismissed(profile_id).any(|t| t == tag)
    }

    fn reload(&mut self) -> Result<()> {
        self.profiles = self.store.list()?;
        Ok(())
    }

    fn save_settings(&self) -> Result<()> {
        self.settings.save(&self.data.settings())
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    fn temp_data(name: &str) -> DataDir {
        let dir = std::env::temp_dir().join(format!("xmltocsv-lib-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        DataDir::new(dir)
    }

    #[test]
    fn save_select_delete_flow() {
        let data = temp_data("flow");
        let (mut lib, err) = Library::load(data.clone());
        assert!(err.is_none());
        assert_eq!(lib.current().id, BUILTIN_ID);

        let mut draft = lib.current().clone();
        draft.name = "Vlastný".into();
        let saved = lib.save(draft).unwrap();
        assert_eq!(lib.current().id, saved.id);

        // Voľba profilu prežije reštart.
        let (lib2, _) = Library::load(data.clone());
        assert_eq!(lib2.current().name, "Vlastný");

        lib.delete(&saved.id).unwrap();
        assert_eq!(lib.current().id, BUILTIN_ID);
        assert_eq!(lib.profiles().len(), 1);
    }

    #[test]
    fn ignoring_tags_on_builtin_and_custom_profile() {
        let data = temp_data("ignore");
        let (mut lib, _) = Library::load(data);
        lib.ignore_tags(vec!["NOVA".into()]).unwrap();
        assert!(lib.is_dismissed(BUILTIN_ID, "NOVA"));
        assert!(!lib.current().ignored_tags.contains(&"NOVA".to_string()));

        let mut draft = lib.current().clone();
        draft.name = "Iný".into();
        lib.save(draft).unwrap();
        lib.ignore_tags(vec!["FOO".into()]).unwrap();
        assert!(lib.current().ignored_tags.contains(&"FOO".to_string()));
    }
}
