//! Prevod XML súborov na CSV podľa profilu.

use std::path::{Path, PathBuf};

use crate::error::{Error, Result};
use crate::measurement::{Measurement, TagInfo};
use crate::profile::Profile;
use crate::table::{self, Table};

/// Výsledok prevodu jedného súboru.
#[derive(Debug, Clone, PartialEq)]
pub struct ConvertReport {
    pub output: PathBuf,
    pub rows: usize,
    pub skipped: usize,
    pub missing: usize,
    /// Veličiny z XML, ktoré profil nezapisuje ani neignoruje.
    pub unused_tags: Vec<TagInfo>,
}

pub fn convert_file(input: &Path, output: &Path, profile: &Profile) -> Result<ConvertReport> {
    profile.validate()?;
    let m = Measurement::read(input)?;
    let table = Table::build(&m, profile, None);
    std::fs::write(output, table.to_csv()?).map_err(Error::WriteCsv)?;
    Ok(ConvertReport {
        output: output.to_path_buf(),
        rows: table.rows.len(),
        skipped: table.skipped,
        missing: table.missing,
        unused_tags: table::unused_tags(&m, profile),
    })
}

/// Prvých `rows` riadkov výslednej tabuľky pre náhľad v editore.
pub fn preview(input: &Path, profile: &Profile, rows: usize) -> Result<Table> {
    let m = Measurement::read(input)?;
    Ok(Table::build(&m, profile, Some(rows)))
}

/// Cesta k výstupnému CSV: podľa vzoru názvu v profile, v priečinku `dir`
/// alebo vedľa vstupného súboru.
pub fn output_path(input: &Path, profile: &Profile, dir: Option<&Path>) -> PathBuf {
    let stem = input.file_stem().map(|s| s.to_string_lossy().into_owned()).unwrap_or_default();
    let mut name = profile.file_name.replace("{nazov}", &stem);
    if !name.to_lowercase().ends_with(".csv") {
        name.push_str(".csv");
    }
    let dir = dir.or_else(|| input.parent()).unwrap_or(Path::new(""));
    dir.join(name)
}

/// Výsledok prevodu viacerých súborov naraz.
#[derive(Debug, Clone, Default)]
pub struct Batch {
    /// Pre každý vstupný súbor: vstup a výsledok (chyba ako text pre používateľa).
    pub files: Vec<(PathBuf, Result<ConvertReport, String>)>,
    /// Nepoužité veličiny zo všetkých súborov, bez duplicít, v poradí výskytu.
    pub unused_tags: Vec<TagInfo>,
}

/// Prevedie súbory postupne; chyba jedného súboru nezastaví ostatné.
pub fn convert_batch(jobs: &[(PathBuf, PathBuf)], profile: &Profile) -> Batch {
    let mut batch = Batch::default();
    for (input, output) in jobs {
        let result = convert_file(input, output, profile);
        if let Ok(report) = &result {
            for t in &report.unused_tags {
                match batch.unused_tags.iter_mut().find(|u| u.tag == t.tag) {
                    Some(existing) => *existing = t.clone(),
                    None => batch.unused_tags.push(t.clone()),
                }
            }
        }
        batch.files.push((input.clone(), result.map_err(|e| e.to_string())));
    }
    batch
}

pub fn is_xml(path: &Path) -> bool {
    path.extension().is_some_and(|e| e.eq_ignore_ascii_case("xml"))
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::profile::builtin;

    #[test]
    fn output_name() {
        let p = builtin();
        let out = output_path(Path::new("/a/b/Jedynka.XML"), &p, None);
        assert_eq!(out, Path::new("/a/b/MeranieMPX_Jedynka.csv"));
        let out = output_path(Path::new("/a/b/Jedynka.XML"), &p, Some(Path::new("/c")));
        assert_eq!(out, Path::new("/c/MeranieMPX_Jedynka.csv"));
    }

    #[test]
    fn appends_csv_extension() {
        let mut p = builtin();
        p.file_name = "{nazov}_out".into();
        assert_eq!(output_path(Path::new("x.xml"), &p, None), Path::new("x_out.csv"));
    }

    #[test]
    fn converts_fixture_file() {
        let dir = std::env::temp_dir().join(format!("xmltocsv-test-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let input = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/Jedynka.XML");
        let output = output_path(&input, &builtin(), Some(&dir));
        let report = convert_file(&input, &output, &builtin()).unwrap();
        assert_eq!((report.rows, report.skipped, report.missing), (642, 10, 0));
        assert!(report.unused_tags.is_empty());
        assert!(std::fs::metadata(&output).unwrap().len() > 0);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn batch_continues_after_failure_and_collects_unused_tags() {
        let dir = std::env::temp_dir().join(format!("xmltocsv-batch-{}", std::process::id()));
        std::fs::create_dir_all(&dir).unwrap();
        let good = Path::new(env!("CARGO_MANIFEST_DIR")).join("tests/fixtures/Jedynka.XML");
        let mut p = builtin();
        p.columns.retain(|c| c.name != "AM Depth");
        let jobs = vec![
            (dir.join("chyba.xml"), dir.join("a.csv")),
            (good.clone(), dir.join("b.csv")),
            (good, dir.join("c.csv")),
        ];
        let batch = convert_batch(&jobs, &p);
        assert!(batch.files[0].1.as_ref().unwrap_err().starts_with("Súbor sa nedá načítať"));
        assert!(batch.files[1].1.is_ok() && batch.files[2].1.is_ok());
        assert_eq!(batch.unused_tags.len(), 1);
        std::fs::remove_dir_all(dir).unwrap();
    }

    #[test]
    fn detects_xml_extension() {
        assert!(is_xml(Path::new("a/B.XML")));
        assert!(!is_xml(Path::new("a/b.csv")));
    }
}
