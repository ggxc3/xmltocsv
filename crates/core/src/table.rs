use crate::error::Result;
use crate::measurement::{Measurement, TagInfo};
use crate::profile::{Profile, Source};

const STATS: [&str; 3] = ["Min", "Average", "Max"];

/// Výsledná CSV tabuľka.
#[derive(Debug, Clone, PartialEq)]
pub struct Table {
    pub header: Vec<String>,
    pub units: Vec<String>,
    pub rows: Vec<Vec<String>>,
    /// Počet bodov v XML (pred preskočením).
    pub total_points: usize,
    pub skipped: usize,
    /// Počet buniek, pre ktoré v XML chýbala hodnota.
    pub missing: usize,
}

impl Table {
    /// Zostaví tabuľku podľa profilu. `limit` obmedzí počet riadkov (pre náhľad).
    pub fn build(m: &Measurement, profile: &Profile, limit: Option<usize>) -> Self {
        let mut header = Vec::new();
        let mut units = Vec::new();
        for c in &profile.columns {
            if c.triple {
                for s in STATS {
                    header.push(format!("{} ({s})", c.name));
                    units.push(c.unit.clone());
                }
            } else {
                header.push(c.name.clone());
                units.push(c.unit.clone());
            }
        }

        let skipped = profile.skip.min(m.points.len());
        let take = limit.unwrap_or(usize::MAX);
        let mut missing = 0;
        let mut rows = Vec::new();

        for p in m.points.iter().skip(skipped).take(take) {
            let mut row = Vec::with_capacity(header.len());
            for c in &profile.columns {
                let value = match &c.source {
                    Source::Date => format_date(&p.date),
                    Source::Time => p.time.clone(),
                    Source::Constant { value } => value.clone(),
                    Source::Measure { tag } => match p.measures.get(tag) {
                        Some(raw) => match raw.trim().parse::<f64>() {
                            Ok(v) => py_float(transform(v, c.multiply, c.offset)),
                            // Nečíselnú hodnotu (napr. "---") necháme tak, ako je.
                            Err(_) => raw.clone(),
                        },
                        None => {
                            missing += 1;
                            String::new()
                        }
                    },
                };
                let n = if c.triple { STATS.len() } else { 1 };
                row.extend(std::iter::repeat_n(value, n));
            }
            rows.push(row);
        }

        Table { header, units, rows, total_points: m.points.len(), skipped, missing }
    }

    /// Počet riadkov, ktoré by mala úplná tabuľka (body po preskočení).
    pub fn available_rows(&self) -> usize {
        self.total_points - self.skipped
    }

    pub fn to_csv(&self) -> Result<Vec<u8>> {
        let mut w = csv::WriterBuilder::new().terminator(csv::Terminator::CRLF).from_writer(Vec::new());
        w.write_record(&self.header)?;
        w.write_record(&self.units)?;
        for r in &self.rows {
            w.write_record(r)?;
        }
        Ok(w.into_inner().map_err(|e| csv::Error::from(e.into_error()))?)
    }
}

/// Násobok a posun sa aplikujú iba ak menia hodnotu, aby výsledok
/// zostal bit po bite rovnaký ako v pôvodnom programe (napr. -0.0).
fn transform(v: f64, multiply: f64, offset: f64) -> f64 {
    let mut v = v;
    if multiply != 1.0 {
        v *= multiply;
    }
    if offset != 0.0 {
        v += offset;
    }
    v
}

/// Formát čísla ako Python `repr(float)` – tak ho zapisoval pôvodný program.
pub fn py_float(v: f64) -> String {
    let s = format!("{v:?}");
    match s.find('e') {
        Some(pos) => {
            let (mantissa, exp) = (&s[..pos], &s[pos + 1..]);
            let exp: i32 = exp.parse().unwrap_or(0);
            let sign = if exp < 0 { '-' } else { '+' };
            format!("{mantissa}e{sign}{:02}", exp.abs())
        }
        None => s,
    }
}

/// `2026-04-22` -> `22.04.2026`
fn format_date(d: &str) -> String {
    let parts: Vec<&str> = d.split('-').collect();
    match parts.as_slice() {
        [y, m, dd] => format!("{dd}.{m}.{y}"),
        _ => d.to_string(),
    }
}

/// Veličiny z XML, ktoré profil nepoužíva ani neignoruje.
pub fn unused_tags(m: &Measurement, profile: &Profile) -> Vec<TagInfo> {
    let used: Vec<&str> = profile.used_tags().collect();
    m.tag_infos().filter(|t| !used.contains(&t.tag.as_str()) && !profile.ignored_tags.contains(&t.tag)).collect()
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::profile::builtin;

    const XML: &str = include_str!("../tests/fixtures/Jedynka.XML");
    const ORIGINAL_CSV: &[u8] = include_bytes!("../tests/fixtures/MeranieMPX_Jedynka.csv");

    #[test]
    fn reproduces_original_program_output() {
        // Pôvodný program nemal AM Depth – bez neho musí byť výstup identický.
        let mut p = builtin();
        p.columns.retain(|c| c.name != "AM Depth");
        let m = Measurement::parse(XML).unwrap();
        let csv = Table::build(&m, &p, None).to_csv().unwrap();
        assert!(csv == ORIGINAL_CSV, "výstup sa líši od pôvodného CSV");
    }

    #[test]
    fn builtin_adds_am_depth() {
        let m = Measurement::parse(XML).unwrap();
        let t = Table::build(&m, &builtin(), None);
        assert_eq!(t.rows.len(), 642);
        assert_eq!(t.skipped, 10);
        assert_eq!(t.missing, 0);
        let i = t.header.iter().position(|h| h == "AM Depth (Min)").unwrap();
        assert_eq!(t.header[i + 3], "GPS Longitude");
        assert_eq!(t.units[i], "%");
        // bod id=11 má AMDEPTH 10.3
        assert_eq!(&t.rows[0][i..i + 3], ["10.3", "10.3", "10.3"]);
    }

    #[test]
    fn builtin_reports_no_unused_tags() {
        let m = Measurement::parse(XML).unwrap();
        assert!(unused_tags(&m, &builtin()).is_empty());
        let mut p = builtin();
        p.columns.retain(|c| c.name != "AM Depth");
        let unused = unused_tags(&m, &p);
        assert_eq!(unused, [TagInfo { tag: "AMDEPTH".into(), units: "%".into() }]);
    }

    #[test]
    fn preview_limit() {
        let m = Measurement::parse(XML).unwrap();
        let t = Table::build(&m, &builtin(), Some(3));
        assert_eq!(t.rows.len(), 3);
        assert_eq!(t.available_rows(), 642);
    }

    #[test]
    fn python_float_format() {
        assert_eq!(py_float(66100.0), "66100.0");
        assert_eq!(py_float(64.9 * 1000.0), "64900.00000000001");
        assert_eq!(py_float(74.9 - 107.0), "-32.099999999999994");
        assert_eq!(py_float(-0.0), "-0.0");
        assert_eq!(py_float(1e16), "1e+16");
        assert_eq!(py_float(1.5e-5), "1.5e-05");
        assert_eq!(py_float(0.0001), "0.0001");
    }

    #[test]
    fn rejects_xml_without_points() {
        let err = Measurement::parse("<ROOT/>").unwrap_err();
        assert_eq!(err.to_string(), "V XML sa nenašli žiadne meracie body (CPOINT).");
    }
}
