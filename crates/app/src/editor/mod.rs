//! Editor profilu: názov, preskočené body, vzor názvu súboru, stĺpce a náhľad.

mod column_row;
mod preview;

use std::path::{Path, PathBuf};

use gpui_kit::assets::IconName as Lucide;
use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::checkbox::Checkbox;
use gpui_kit::component::input::{Input, InputEvent, InputState, NumberInput};
use gpui_kit::component::scroll::ScrollableElement;
use gpui_kit::component::select::SelectEvent;
use gpui_kit::component::tooltip::Tooltip;
use gpui_kit::component::{ActiveTheme, Disableable, IconName, Sizable, StyledExt, WindowExt, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use xmltocsv_core::known_tags::KNOWN_TAGS;
use xmltocsv_core::library::Library;
use xmltocsv_core::measurement::Measurement;
use xmltocsv_core::profile::{Column, Profile, SourceKind};
use xmltocsv_core::store::ProfileStore;

use self::column_row::{ColumnRow, parse_number};
use self::preview::{Preview, empty_state};
use crate::file_dialogs;
use crate::ui::{self, Notice};

pub enum EditorEvent {
    /// Editor sa má zavrieť (uložené, zmazané alebo zahodené zmeny).
    Close,
}

/// Šírky stĺpcov tabuľky stĺpcov; hlavička aj riadky ich zdieľajú.
mod widths {
    pub const MOVE: f32 = 44.;
    pub const SOURCE: f32 = 160.;
    /// Názov sa rozťahuje; toto je jeho najmenšia šírka.
    pub const NAME: f32 = 110.;
    pub const UNIT: f32 = 56.;
    pub const TRANSFORM: f32 = 148.;
    pub const TRIPLE: f32 = 76.;
    pub const DELETE: f32 = 24.;
    pub const GAP: f32 = 8.;
    /// Vodorovný okraj riadku.
    pub const PAD: f32 = 12.;
    /// Najmenšia šírka tabuľky; pod ňou sa tabuľka posúva vodorovne.
    pub const TOTAL: f32 = MOVE + SOURCE + NAME + UNIT + TRANSFORM + TRIPLE + DELETE + 6. * GAP + 2. * PAD;
}

pub struct EditorView {
    library: Entity<Library>,
    /// Upravovaný profil; jediný zdroj pravdy pre hodnoty v ovládacích prvkoch.
    draft: Profile,
    dirty: bool,
    name: Entity<InputState>,
    skip: Entity<InputState>,
    file_name: Entity<InputState>,
    /// Riadky v rovnakom poradí ako `draft.columns`.
    rows: Vec<ColumnRow>,
    row_subscriptions: Vec<(u64, Vec<Subscription>)>,
    next_row_key: u64,
    preview: Option<Preview>,
    _subscriptions: Vec<Subscription>,
}

impl EventEmitter<EditorEvent> for EditorView {}

impl EditorView {
    /// `draft` sú už rozpracované zmeny (napr. pridané nepoužité veličiny);
    /// bez neho sa upravuje aktuálny profil.
    pub fn new(
        library: Entity<Library>,
        draft: Option<Profile>,
        preview_file: Option<PathBuf>,
        window: &mut Window,
        cx: &mut Context<Self>,
    ) -> Self {
        let dirty = draft.is_some();
        let draft = draft.unwrap_or_else(|| library.read(cx).current().clone());

        let name = cx.new(|cx| InputState::new(window, cx).placeholder("Názov profilu"));
        let skip = cx.new(|cx| InputState::new(window, cx).min(0.).step(1.));
        let file_name = cx.new(|cx| InputState::new(window, cx));
        let subscriptions = vec![
            cx.subscribe_in(&name, window, |this, input, event, _, cx| {
                if matches!(event, InputEvent::Change) {
                    this.draft.name = input.read(cx).value().to_string();
                    this.mark_dirty(cx);
                }
            }),
            cx.subscribe_in(&skip, window, |this, input, event, _, cx| {
                if matches!(event, InputEvent::Change) {
                    let n = parse_number(&input.read(cx).value(), 0.);
                    this.draft.skip = if n.is_finite() && n > 0. { n as usize } else { 0 };
                    this.mark_dirty(cx);
                }
            }),
            cx.subscribe_in(&file_name, window, |this, input, event, _, cx| {
                if matches!(event, InputEvent::Change) {
                    this.draft.file_name = input.read(cx).value().to_string();
                    this.mark_dirty(cx);
                }
            }),
        ];

        let mut this = Self {
            library,
            draft: Profile::clone(&draft),
            dirty,
            name,
            skip,
            file_name,
            rows: Vec::new(),
            row_subscriptions: Vec::new(),
            next_row_key: 0,
            preview: None,
            _subscriptions: subscriptions,
        };
        this.set_draft(draft, dirty, window, cx);
        if let Some(file) = preview_file {
            this.load_preview(file, window, cx);
        }
        this
    }

    #[cfg(test)]
    pub fn draft(&self) -> &Profile {
        &self.draft
    }

    #[cfg(test)]
    pub fn preview_state(&self) -> Option<&'static str> {
        self.preview.as_ref().map(Preview::state)
    }

    #[cfg(test)]
    pub fn is_dirty(&self) -> bool {
        self.dirty
    }

    pub fn preview_file(&self) -> Option<&Path> {
        self.preview.as_ref().map(Preview::file)
    }

    /// Nahradí upravovaný profil a obnoví všetky ovládacie prvky.
    fn set_draft(&mut self, draft: Profile, dirty: bool, window: &mut Window, cx: &mut Context<Self>) {
        self.draft = draft;
        self.dirty = dirty;
        let set = |input: &Entity<InputState>, text: String, window: &mut Window, cx: &mut Context<Self>| {
            input.update(cx, |s, cx| s.set_value(text, window, cx));
        };
        set(&self.name, self.draft.name.clone(), window, cx);
        set(&self.skip, self.draft.skip.to_string(), window, cx);
        set(&self.file_name, self.draft.file_name.clone(), window, cx);

        self.rows.clear();
        self.row_subscriptions.clear();
        let columns = self.draft.columns.clone();
        for column in &columns {
            let row = self.new_row(column, window, cx);
            self.rows.push(row);
        }
        cx.notify();
    }

    fn mark_dirty(&mut self, cx: &mut Context<Self>) {
        self.dirty = true;
        cx.notify();
    }

    // ---------- stĺpce ----------

    /// Veličiny v ponuke zdroja: známe, z načítaného XML a tie, ktoré profil už používa.
    fn tag_options(&self) -> Vec<String> {
        let mut tags: Vec<String> = KNOWN_TAGS.iter().map(|k| k.tag.to_string()).collect();
        let xml = self.preview.iter().flat_map(|p| p.tags()).map(|(t, _)| t);
        let used = self.draft.used_tags().map(str::to_string);
        for tag in xml.chain(used) {
            if !tags.contains(&tag) {
                tags.push(tag);
            }
        }
        tags
    }

    fn new_row(&mut self, column: &Column, window: &mut Window, cx: &mut Context<Self>) -> ColumnRow {
        let key = self.next_row_key;
        self.next_row_key += 1;
        let row = ColumnRow::new(key, column, &self.tag_options(), window, cx);

        let text = |this: &mut Self,
                    key: u64,
                    input: &Entity<InputState>,
                    cx: &mut Context<Self>,
                    apply: fn(&mut Column, &str)| {
            if let Some(ix) = this.row_index(key) {
                apply(&mut this.draft.columns[ix], &input.read(cx).value());
                this.mark_dirty(cx);
            }
        };
        let on_change = move |apply: fn(&mut Column, &str)| {
            move |this: &mut Self,
                  input: &Entity<InputState>,
                  event: &InputEvent,
                  _: &mut Window,
                  cx: &mut Context<Self>| {
                if matches!(event, InputEvent::Change) {
                    text(this, key, input, cx, apply);
                }
            }
        };
        let subscriptions = vec![
            cx.subscribe_in(&row.name, window, on_change(|c, v| c.name = v.to_string())),
            cx.subscribe_in(&row.unit, window, on_change(|c, v| c.unit = v.to_string())),
            cx.subscribe_in(&row.multiply, window, on_change(|c, v| c.multiply = parse_number(v, 1.))),
            cx.subscribe_in(&row.offset, window, on_change(|c, v| c.offset = parse_number(v, 0.))),
            cx.subscribe_in(
                &row.value,
                window,
                on_change(|c, v| {
                    if let xmltocsv_core::profile::Source::Constant { value } = &mut c.source {
                        *value = v.to_string();
                    }
                }),
            ),
            cx.subscribe_in(&row.source, window, move |this, _, event, window, cx| {
                let SelectEvent::Confirm(Some(kind)) = event else { return };
                this.change_source(key, kind.clone(), window, cx);
            }),
        ];
        self.row_subscriptions.push((key, subscriptions));
        row
    }

    fn row_index(&self, key: u64) -> Option<usize> {
        self.rows.iter().position(|r| r.key == key)
    }

    fn change_source(&mut self, key: u64, kind: SourceKind, window: &mut Window, cx: &mut Context<Self>) {
        let Some(ix) = self.row_index(key) else { return };
        let units = match &kind {
            SourceKind::Measure(tag) => self.preview.as_ref().and_then(|p| p.units_of(tag)).map(str::to_string),
            _ => None,
        };
        let column = &mut self.draft.columns[ix];
        column.set_source(kind, units.as_deref());
        self.rows[ix].sync(&self.draft.columns[ix], window, cx);
        self.mark_dirty(cx);
    }

    fn set_triple(&mut self, key: u64, triple: bool, cx: &mut Context<Self>) {
        if let Some(ix) = self.row_index(key) {
            self.draft.columns[ix].triple = triple;
            self.mark_dirty(cx);
        }
    }

    fn move_row(&mut self, key: u64, up: bool, cx: &mut Context<Self>) {
        let Some(ix) = self.row_index(key) else { return };
        let other = if up { ix.checked_sub(1) } else { Some(ix + 1).filter(|&i| i < self.rows.len()) };
        if let Some(other) = other {
            self.draft.columns.swap(ix, other);
            self.rows.swap(ix, other);
            self.mark_dirty(cx);
        }
    }

    fn delete_row(&mut self, key: u64, cx: &mut Context<Self>) {
        if let Some(ix) = self.row_index(key) {
            self.draft.columns.remove(ix);
            self.rows.remove(ix);
            self.row_subscriptions.retain(|(k, _)| *k != key);
            self.mark_dirty(cx);
        }
    }

    fn add_column(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let column = Column::blank();
        let row = self.new_row(&column, window, cx);
        row.focus_source(window, cx);
        self.draft.columns.push(column);
        self.rows.push(row);
        self.mark_dirty(cx);
    }

    // ---------- náhľad ----------

    /// Načíta XML pre náhľad (na pozadí) a doplní jeho veličiny do ponuky.
    pub fn load_preview(&mut self, file: PathBuf, window: &mut Window, cx: &mut Context<Self>) {
        self.preview = Some(Preview::loading(file.clone()));
        cx.notify();
        cx.spawn_in(window, async move |this, cx| {
            let path = file.clone();
            let result = cx.background_spawn(async move { Measurement::read(&path).map_err(|e| e.to_string()) }).await;
            this.update_in(cx, |this, window, cx| {
                // Medzitým mohol byť vybraný iný súbor.
                let Some(preview) = this.preview.as_mut().filter(|p| p.file() == file) else { return };
                preview.set_loaded(result);
                this.refresh_source_options(window, cx);
                cx.notify();
            })
        })
        .detach();
    }

    fn refresh_source_options(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        let tags = self.tag_options();
        for (row, column) in self.rows.iter().zip(&self.draft.columns) {
            row.set_source_options(&tags, column, window, cx);
        }
    }

    // ---------- akcie ----------

    /// Ak sú neuložené zmeny, opýta sa, či ich zahodiť.
    fn confirm_discard(&self, window: &mut Window, cx: &mut App) -> impl Future<Output = bool> + use<> {
        let answer = self.dirty.then(|| {
            window.prompt(
                PromptLevel::Warning,
                "Zahodiť neuložené zmeny v profile?",
                None,
                &[PromptButton::new("Zahodiť"), PromptButton::cancel("Zostať")],
                cx,
            )
        });
        async move {
            match answer {
                Some(answer) => matches!(answer.await, Ok(0)),
                None => true,
            }
        }
    }

    fn back(&mut self, _: &ClickEvent, window: &mut Window, cx: &mut Context<Self>) {
        let confirm = self.confirm_discard(window, cx);
        cx.spawn_in(window, async move |this, cx| {
            if !confirm.await {
                return Ok(());
            }
            this.update(cx, |_, cx| cx.emit(EditorEvent::Close))
        })
        .detach();
    }

    fn save(&mut self, _: &ClickEvent, window: &mut Window, cx: &mut Context<Self>) {
        let draft = self.draft.clone();
        let result = self.library.update(cx, |lib, cx| {
            let result = lib.save(draft);
            // Bez zmeny nenotifikujeme: pozorovatelia by zahodili svoj stav.
            if result.is_ok() {
                cx.notify();
            }
            result
        });
        match result {
            Ok(saved) => {
                self.dirty = false;
                window.push_notification(format!("Profil „{}“ uložený.", saved.name), cx);
                cx.emit(EditorEvent::Close);
            }
            Err(e) => ui::show_error(window, cx, "Profil sa nedá uložiť", e.to_string()),
        }
    }

    fn reset(&mut self, _: &ClickEvent, window: &mut Window, cx: &mut Context<Self>) {
        let saved = {
            let lib = self.library.read(cx);
            lib.get(&self.draft.id).unwrap_or(lib.current()).clone()
        };
        self.set_draft(saved, false, window, cx);
    }

    fn delete(&mut self, _: &ClickEvent, window: &mut Window, cx: &mut Context<Self>) {
        let id = self.draft.id.clone();
        let answer = window.prompt(
            PromptLevel::Warning,
            &format!("Naozaj zmazať profil „{}“?", self.draft.name),
            None,
            &[PromptButton::new("Zmazať"), PromptButton::cancel("Nie")],
            cx,
        );
        cx.spawn_in(window, async move |this, cx| {
            if !matches!(answer.await, Ok(0)) {
                return Ok(());
            }
            this.update_in(cx, |this, window, cx| {
                let result = this.library.update(cx, |lib, cx| {
                    let result = lib.delete(&id);
                    // Bez zmeny nenotifikujeme: pozorovatelia by zahodili svoj stav.
                    if result.is_ok() {
                        cx.notify();
                    }
                    result
                });
                match result {
                    Ok(()) => {
                        this.dirty = false;
                        window.push_notification("Profil zmazaný.", cx);
                        cx.emit(EditorEvent::Close);
                    }
                    Err(e) => ui::show_error(window, cx, "Profil sa nedá zmazať", e.to_string()),
                }
            })
        })
        .detach();
    }

    fn export(&mut self, _: &ClickEvent, window: &mut Window, cx: &mut Context<Self>) {
        let profile = self.draft.clone();
        let picked = file_dialogs::save_profile(window, &format!("{}.json", profile.name));
        cx.spawn_in(window, async move |_, cx| {
            let Some(path) = picked.await else { return Ok(()) };
            let result = ProfileStore::export(&profile, &path);
            cx.update(|window, cx| match result {
                Ok(()) => window.push_notification("Profil exportovaný.", cx),
                Err(e) => ui::show_error(window, cx, "Export zlyhal", e.to_string()),
            })
        })
        .detach();
    }

    fn import(&mut self, _: &ClickEvent, window: &mut Window, cx: &mut Context<Self>) {
        let confirm = self.confirm_discard(window, cx);
        cx.spawn_in(window, async move |this, cx| {
            if !confirm.await {
                return Ok(());
            }
            let Some(path) = cx.update(|window, _| file_dialogs::pick_profile(window))?.await else { return Ok(()) };
            this.update_in(cx, |this, window, cx| {
                let result = this.library.update(cx, |lib, cx| {
                    let result = lib.import(&path);
                    // Bez zmeny nenotifikujeme: pozorovatelia by zahodili svoj stav.
                    if result.is_ok() {
                        cx.notify();
                    }
                    result
                });
                match result {
                    Ok(profile) => {
                        window.push_notification(format!("Profil „{}“ importovaný.", profile.name), cx);
                        this.set_draft(profile, false, window, cx);
                    }
                    Err(e) => ui::show_error(window, cx, "Import zlyhal", e.to_string()),
                }
            })
        })
        .detach();
    }

    // ---------- vykreslenie ----------

    fn render_header(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let save_label = if self.draft.builtin { "Uložiť ako nový profil" } else { "Uložiť" };
        ui::header(cx)
            .pl_3()
            .child(
                Button::new("back")
                    .ghost()
                    .small()
                    .icon(IconName::ArrowLeft)
                    .label("Späť")
                    .on_click(cx.listener(Self::back)),
            )
            .child(div().flex_none().w_px().h(px(20.)).bg(cx.theme().border))
            .child(Input::new(&self.name).appearance(false).font_semibold().flex_1())
            .when(self.dirty, |d| {
                d.child(Button::new("reset").ghost().small().label("Zahodiť zmeny").on_click(cx.listener(Self::reset)))
            })
            .child(Button::new("save").primary().small().label(save_label).on_click(cx.listener(Self::save)))
    }

    fn render_settings(&self, cx: &mut Context<Self>) -> impl IntoElement {
        const LABEL: f32 = 128.;
        let field = |label: &'static str| {
            h_flex()
                .gap_3()
                .text_sm()
                .child(div().flex_none().w(px(LABEL)).text_color(cx.theme().muted_foreground).child(label))
        };
        ui::section("Všeobecné", None)
            .child(
                field("Preskočiť prvých")
                    .child(div().w(px(120.)).child(NumberInput::new(&self.skip).small()))
                    .child("meracích bodov"),
            )
            .child(
                field("Názov súboru")
                    .child(Input::new(&self.file_name).small().w(px(260.)))
                    .child(ui::hint("{nazov} = názov XML súboru", cx)),
            )
    }

    fn render_columns(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let muted = theme.muted_foreground;
        let cell = |w: f32| div().flex_none().w(px(w));
        let name_cell = || div().flex_1().min_w(px(widths::NAME));
        let row_base = || h_flex().gap(px(widths::GAP)).px(px(widths::PAD));
        let header = row_base()
            .h(px(32.))
            .bg(theme.muted.opacity(0.6))
            .border_b_1()
            .border_color(theme.border)
            .text_xs()
            .font_medium()
            .text_color(muted)
            .whitespace_nowrap()
            .child(cell(widths::MOVE))
            .child(cell(widths::SOURCE).child("Zdroj"))
            .child(name_cell().child("Názov v CSV"))
            .child(cell(widths::UNIT).child("Jednotka"))
            .child(cell(widths::TRANSFORM).child("Prevod / hodnota"))
            .child(
                cell(widths::TRIPLE)
                    .id("triple-head")
                    .text_center()
                    .child("Min/Avg/Max")
                    .tooltip(|window, cx| Tooltip::new("Zapísať ako Min / Average / Max").build(window, cx)),
            )
            .child(cell(widths::DELETE));

        let last = self.rows.len().saturating_sub(1);
        let row_border = theme.border.opacity(0.7);
        let row_hover = theme.muted.opacity(0.35);
        let rows = self.rows.iter().zip(&self.draft.columns).enumerate().map(|(ix, (row, column))| {
            let key = row.key;
            row_base()
                .id(("column", key))
                .h(px(40.))
                .when(ix < last, |d| d.border_b_1().border_color(row_border))
                .hover(move |s| s.bg(row_hover))
                .child(
                    cell(widths::MOVE)
                        .flex()
                        .gap_0p5()
                        .child(
                            Button::new(("up", key))
                                .ghost()
                                .xsmall()
                                .icon(IconName::ChevronUp)
                                .tooltip("Posunúť hore")
                                .disabled(ix == 0)
                                .on_click(cx.listener(move |this, _, _, cx| this.move_row(key, true, cx))),
                        )
                        .child(
                            Button::new(("down", key))
                                .ghost()
                                .xsmall()
                                .icon(IconName::ChevronDown)
                                .tooltip("Posunúť dole")
                                .disabled(ix == last)
                                .on_click(cx.listener(move |this, _, _, cx| this.move_row(key, false, cx))),
                        ),
                )
                .child(cell(widths::SOURCE).child(row.render_source()))
                .child(name_cell().child(row.render_name()))
                .child(cell(widths::UNIT).child(row.render_unit()))
                .child(cell(widths::TRANSFORM).child(row.render_transform(column, muted)))
                .child(
                    cell(widths::TRIPLE).flex().justify_center().child(
                        Checkbox::new(("triple", key))
                            .checked(column.triple)
                            .tooltip("Zapísať ako Min / Average / Max")
                            .on_click(
                                cx.listener(move |this, checked: &bool, _, cx| this.set_triple(key, *checked, cx)),
                            ),
                    ),
                )
                .child(
                    cell(widths::DELETE).child(
                        ui::quiet_danger(("delete", key), Lucide::Trash, cx)
                            .tooltip("Odstrániť stĺpec")
                            .on_click(cx.listener(move |this, _, _, cx| this.delete_row(key, cx))),
                    ),
                )
        });

        let add = Button::new("add-column")
            .outline()
            .xsmall()
            .icon(IconName::Plus)
            .label("Pridať stĺpec")
            .on_click(cx.listener(|this, _, window, cx| this.add_column(window, cx)));
        let title = format!("Stĺpce v CSV · {}", self.draft.columns.len());
        ui::section(title, Some(add.into_any_element())).child(
            ui::framed(cx).child(
                div()
                    .id("columns-scroll")
                    .overflow_x_scrollbar()
                    .child(v_flex().min_w(px(widths::TOTAL)).child(header).children(rows)),
            ),
        )
    }

    fn render_preview(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let file_name =
            self.preview_file().and_then(Path::file_name).map(|n| n.to_string_lossy().into_owned()).unwrap_or_default();
        let content = match &self.preview {
            Some(preview) => preview.render(&self.draft, cx),
            None => empty_state("Pretiahni sem XML súbor a uvidíš, ako bude CSV vyzerať.", cx).into_any_element(),
        };
        ui::section("Náhľad", Some(ui::hint(file_name, cx).into_any_element()))
            .id("preview")
            .rounded(cx.theme().radius_lg)
            .drag_over::<ExternalPaths>(|s, _, _, cx| s.bg(cx.theme().drop_target))
            .child(content)
    }

    fn render_actions(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let buttons = h_flex()
            .gap_1()
            // Ghost tlačidlá majú vnútorný okraj; posun zarovná ich obsah s hranou sekcií.
            .mx(px(-8.))
            .child(
                Button::new("import")
                    .ghost()
                    .small()
                    .icon(Lucide::Upload)
                    .label("Importovať profil")
                    .on_click(cx.listener(Self::import)),
            )
            .child(
                Button::new("export")
                    .ghost()
                    .small()
                    .icon(Lucide::Download)
                    .label("Exportovať profil")
                    .on_click(cx.listener(Self::export)),
            )
            .child(div().flex_1())
            .when(!self.draft.builtin, |row| {
                row.child(
                    ui::quiet_danger("delete-profile", Lucide::Trash, cx)
                        .small()
                        .label("Zmazať profil")
                        .on_click(cx.listener(Self::delete)),
                )
            });
        div().pt_4().border_t_1().border_color(cx.theme().border).child(buttons)
    }
}

impl Render for EditorView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        v_flex().size_full().child(self.render_header(cx)).child(
            v_flex()
                .id("editor-scroll")
                .flex_1()
                .min_h_0()
                .overflow_y_scrollbar()
                .px_5()
                .py_5()
                .gap_8()
                .when(self.draft.builtin, |d| {
                    d.child(Notice::new("Vstavaný profil sa nedá prepísať — zmeny sa uložia ako nový profil.").subtle())
                })
                .child(self.render_settings(cx))
                .child(self.render_columns(cx))
                .child(self.render_preview(cx))
                .child(self.render_actions(cx)),
        )
    }
}
