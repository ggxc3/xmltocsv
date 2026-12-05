//! Jeden riadok tabuľky stĺpcov v editore: retained stav jeho ovládacích prvkov.

use gpui_kit::component::input::{Input, InputState, NumberInput};
use gpui_kit::component::searchable_list::SearchableListItem;
use gpui_kit::component::select::{SearchableVec, Select, SelectGroup, SelectState};
use gpui_kit::component::{Sizable, h_flex};
use gpui_kit::*;
use xmltocsv_core::known_tags;
use xmltocsv_core::profile::{Column, Source, SourceKind};

/// Položka v ponuke zdroja stĺpca.
#[derive(Clone)]
pub struct SourceOption {
    kind: SourceKind,
    title: SharedString,
}

impl SearchableListItem for SourceOption {
    type Value = SourceKind;

    fn title(&self) -> SharedString {
        self.title.clone()
    }

    fn value(&self) -> &SourceKind {
        &self.kind
    }
}

pub type SourceOptions = SearchableVec<SelectGroup<SourceOption>>;

/// Ponuka zdrojov: dátum, čas, pevná hodnota a veličiny `tags`.
pub fn source_options(tags: &[String]) -> SourceOptions {
    let option = |kind, title: &str| SourceOption { kind, title: title.to_string().into() };
    SearchableVec::new(vec![
        SelectGroup::new("Základné").items([
            option(SourceKind::Date, "Dátum"),
            option(SourceKind::Time, "Čas"),
            option(SourceKind::Constant, "Pevná hodnota"),
        ]),
        SelectGroup::new("Veličiny z XML").items(
            tags.iter().map(|t| SourceOption {
                kind: SourceKind::Measure(t.clone()),
                title: known_tags::option_label(t).into(),
            }),
        ),
    ])
}

/// Text čísla v poli prevodu (`1000`, `-107`, `0.5`).
fn number_text(v: f64) -> String {
    format!("{v}")
}

/// Hodnota z poľa prevodu: prázdne pole = `default`, neplatné číslo = NaN
/// (profil potom neprejde validáciou, rovnako ako v pôvodnej aplikácii).
pub fn parse_number(text: &str, default: f64) -> f64 {
    let text = text.trim();
    if text.is_empty() { default } else { text.parse().unwrap_or(f64::NAN) }
}

/// Ovládacie prvky jedného stĺpca. `key` je stabilná identita riadku,
/// ktorá sa nemení pri presúvaní stĺpcov.
pub struct ColumnRow {
    pub key: u64,
    pub source: Entity<SelectState<SourceOptions>>,
    pub name: Entity<InputState>,
    pub unit: Entity<InputState>,
    pub multiply: Entity<InputState>,
    pub offset: Entity<InputState>,
    pub value: Entity<InputState>,
}

impl ColumnRow {
    pub fn new<V: 'static>(
        key: u64,
        column: &Column,
        tags: &[String],
        window: &mut Window,
        cx: &mut Context<V>,
    ) -> Self {
        let input = |placeholder: &'static str, window: &mut Window, cx: &mut Context<V>| {
            cx.new(|cx| InputState::new(window, cx).placeholder(placeholder))
        };
        let row = Self {
            key,
            source: cx.new(|cx| SelectState::new(source_options(tags), None, window, cx).searchable(true)),
            name: input("", window, cx),
            unit: input("", window, cx),
            multiply: input("1", window, cx),
            offset: input("0", window, cx),
            value: input("hodnota", window, cx),
        };
        row.sync(column, window, cx);
        row
    }

    /// Prenesie hodnoty stĺpca do ovládacích prvkov (bez vyvolania udalostí zmeny).
    pub fn sync<V>(&self, column: &Column, window: &mut Window, cx: &mut Context<V>) {
        let kind = column.source.kind();
        self.source.update(cx, |s, cx| s.set_selected_value(&kind, window, cx));
        let set = |input: &Entity<InputState>, text: String, window: &mut Window, cx: &mut Context<V>| {
            input.update(cx, |s, cx| {
                if s.value() != text.as_str() {
                    s.set_value(text, window, cx);
                }
            });
        };
        set(&self.name, column.name.clone(), window, cx);
        set(&self.unit, column.unit.clone(), window, cx);
        set(&self.multiply, number_text(column.multiply), window, cx);
        set(&self.offset, number_text(column.offset), window, cx);
        let value = match &column.source {
            Source::Constant { value } => value.clone(),
            _ => String::new(),
        };
        set(&self.value, value, window, cx);
    }

    pub fn set_source_options(&self, tags: &[String], column: &Column, window: &mut Window, cx: &mut App) {
        let kind = column.source.kind();
        self.source.update(cx, |s, cx| {
            s.set_items(source_options(tags), window, cx);
            s.set_selected_value(&kind, window, cx);
        });
    }

    pub fn focus_source(&self, window: &mut Window, cx: &mut App) {
        let source = self.source.clone();
        source.update(cx, |s, cx| s.focus(window, cx));
    }

    pub fn render_source(&self) -> impl IntoElement {
        Select::new(&self.source)
            .id(("source", self.key))
            .small()
            .menu_width(px(280.))
            .search_placeholder("Hľadať veličinu…")
    }

    pub fn render_name(&self) -> impl IntoElement {
        Input::new(&self.name).id(("col-name", self.key)).small()
    }

    pub fn render_unit(&self) -> impl IntoElement {
        Input::new(&self.unit).id(("col-unit", self.key)).small()
    }

    /// Prevod pre veličinu, hodnota pre pevný stĺpec, inak pomlčka.
    pub fn render_transform(&self, column: &Column, muted: Hsla) -> AnyElement {
        match &column.source {
            Source::Measure { .. } => h_flex()
                .w_full()
                .gap_1()
                .child(div().text_color(muted).child("×"))
                .child(div().flex_1().min_w_0().child(NumberInput::new(&self.multiply).small().stepper(false)))
                .child(div().text_color(muted).child("+"))
                .child(div().flex_1().min_w_0().child(NumberInput::new(&self.offset).small().stepper(false)))
                .into_any_element(),
            Source::Constant { .. } => Input::new(&self.value).small().into_any_element(),
            Source::Date | Source::Time => div().text_color(muted).child("—").into_any_element(),
        }
    }
}

#[cfg(test)]
mod tests {
    use super::{number_text, parse_number};

    #[test]
    fn number_fields() {
        assert_eq!(number_text(1000.0), "1000");
        assert_eq!(number_text(-107.0), "-107");
        assert_eq!(number_text(0.5), "0.5");
        assert_eq!(parse_number(" ", 1.0), 1.0);
        assert_eq!(parse_number("-107", 0.0), -107.0);
        assert!(parse_number("x", 0.0).is_nan());
    }
}
