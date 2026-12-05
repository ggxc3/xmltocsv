//! Náhľad výsledného CSV v editore: prvé riadky z vybraného XML súboru.

use std::path::{Path, PathBuf};
use std::sync::Arc;

use gpui_kit::assets::IconName as Lucide;
use gpui_kit::component::scroll::ScrollableElement;
use gpui_kit::component::table::{Table as TableView, TableBody, TableCell, TableHead, TableHeader, TableRow};
use gpui_kit::component::{ActiveTheme, Icon, Sizable, v_flex};
use gpui_kit::*;
use xmltocsv_core::measurement::Measurement;
use xmltocsv_core::profile::Profile;
use xmltocsv_core::table::Table;

/// Počet riadkov v náhľade.
pub const PREVIEW_ROWS: usize = 3;

pub enum Source {
    Loading,
    Loaded(Arc<Measurement>),
    Failed(String),
}

/// Vybraný súbor a jeho načítaný obsah. XML sa číta raz; tabuľka sa pri
/// každej zmene profilu zostaví znova z pamäte.
pub struct Preview {
    file: PathBuf,
    source: Source,
}

impl Preview {
    pub fn loading(file: PathBuf) -> Self {
        Self { file, source: Source::Loading }
    }

    #[cfg(test)]
    pub fn state(&self) -> &'static str {
        match &self.source {
            Source::Loading => "loading",
            Source::Loaded(_) => "loaded",
            Source::Failed(_) => "failed",
        }
    }

    pub fn file(&self) -> &Path {
        &self.file
    }

    pub fn set_loaded(&mut self, result: Result<Measurement, String>) {
        self.source = match result {
            Ok(m) => Source::Loaded(Arc::new(m)),
            Err(e) => Source::Failed(e),
        };
    }

    /// Veličiny z XML (prázdne, kým nie je súbor načítaný).
    pub fn tags(&self) -> Vec<(String, String)> {
        match &self.source {
            Source::Loaded(m) => m.tags.iter().map(|(t, u)| (t.clone(), u.clone())).collect(),
            _ => Vec::new(),
        }
    }

    pub fn units_of(&self, tag: &str) -> Option<&str> {
        match &self.source {
            Source::Loaded(m) => m.tags.get(tag).map(String::as_str),
            _ => None,
        }
    }

    pub fn render(&self, profile: &Profile, cx: &App) -> AnyElement {
        match &self.source {
            Source::Loading => empty_state("Načítavam…", cx).into_any_element(),
            Source::Failed(e) => empty_state(e.clone(), cx).text_color(cx.theme().danger).into_any_element(),
            Source::Loaded(m) => render_table(&Table::build(m, profile, Some(PREVIEW_ROWS)), cx),
        }
    }
}

/// Prázdny náhľad: prerušovaný rámček s textom (zároveň cieľ pretiahnutia).
pub fn empty_state(text: impl Into<SharedString>, cx: &App) -> Div {
    let theme = cx.theme();
    v_flex()
        .items_center()
        .gap_2()
        .py_8()
        .px_4()
        .rounded(theme.radius_lg)
        .border_1()
        .border_dashed()
        .border_color(theme.input)
        .text_sm()
        .text_color(theme.muted_foreground)
        .child(Icon::new(Lucide::FileUp).size(px(20.)))
        .child(div().text_center().child(text.into()))
}

/// Šírka stĺpca podľa najdlhšieho textu v ňom (hlavička, jednotka, hodnoty),
/// aby sa dlhé čísla neprekrývali so susedným stĺpcom.
fn column_width(t: &Table, col: usize) -> Pixels {
    const CHAR: f32 = 7.2;
    const PADDING: f32 = 28.;
    let longest = std::iter::once(&t.header[col])
        .chain(t.units.get(col))
        .chain(t.rows.iter().filter_map(|r| r.get(col)))
        .map(|text| text.chars().count())
        .max()
        .unwrap_or(0);
    px((longest as f32 * CHAR + PADDING).clamp(56., 320.))
}

fn render_table(t: &Table, cx: &App) -> AnyElement {
    let muted = cx.theme().muted_foreground;
    let widths: Vec<Pixels> = (0..t.header.len()).map(|col| column_width(t, col)).collect();
    let cell = |col: usize| TableCell::new().w(widths[col]).text_xs().whitespace_nowrap();
    let units = TableRow::new()
        .id("units")
        .children(t.units.iter().enumerate().map(|(col, u)| cell(col).text_color(muted).italic().child(u.clone())));
    let rows = t.rows.iter().enumerate().map(|(ix, r)| {
        TableRow::new().id(("row", ix)).children(r.iter().enumerate().map(|(col, c)| cell(col).child(c.clone())))
    });
    let header = TableRow::new().children(
        t.header
            .iter()
            .enumerate()
            .map(|(col, h)| TableHead::new().w(widths[col]).text_xs().whitespace_nowrap().child(h.clone())),
    );

    v_flex()
        .gap_2()
        .child(
            crate::ui::framed(cx).child(
                div().id("preview-table").overflow_x_scrollbar().child(
                    TableView::new()
                        .xsmall()
                        .child(TableHeader::new().child(header))
                        .child(TableBody::new().child(units).children(rows)),
                ),
            ),
        )
        .child({
            let meta = format!("{} stĺpcov · prvé {} riadky z {}", t.header.len(), t.rows.len(), t.available_rows());
            div()
                .id("preview-meta")
                .role(Role::Status)
                .test_support()
                .aria_label(meta.clone())
                .text_xs()
                .text_color(muted)
                .child(meta)
        })
        .into_any_element()
}
