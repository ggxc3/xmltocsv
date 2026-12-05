//! Hlavná obrazovka: výber profilu, prevod XML súborov a výsledky.

use std::path::{Path, PathBuf};
use std::pin::Pin;

use gpui_kit::assets::IconName as Lucide;

use gpui_kit::component::button::{Button, ButtonVariants};
use gpui_kit::component::searchable_list::SearchableListItem;
use gpui_kit::component::select::{Select, SelectEvent, SelectState};
use gpui_kit::component::spinner::Spinner;
use gpui_kit::component::{ActiveTheme, Disableable, Icon, IconName, Sizable, StyledExt, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;
use xmltocsv_core::conversion::{self, Batch, ConvertReport};
use xmltocsv_core::known_tags;
use xmltocsv_core::library::Library;
use xmltocsv_core::measurement::TagInfo;
use xmltocsv_core::profile::{Column, Profile};

use crate::file_dialogs;
use crate::ui::{self, Notice};

pub enum ConverterEvent {
    /// Otvoriť editor aktuálneho profilu, prípadne s rozpracovanými zmenami.
    EditProfile { draft: Option<Profile> },
}

/// Položka v ponuke profilov.
#[derive(Clone)]
struct ProfileOption {
    id: SharedString,
    name: SharedString,
}

impl SearchableListItem for ProfileOption {
    type Value = SharedString;

    fn title(&self) -> SharedString {
        self.name.clone()
    }

    fn value(&self) -> &SharedString {
        &self.id
    }
}

fn profile_options(library: &Library) -> Vec<ProfileOption> {
    library.profiles().iter().map(|p| ProfileOption { id: p.id.clone().into(), name: p.name.clone().into() }).collect()
}

pub struct ConverterView {
    library: Entity<Library>,
    profile_select: Entity<SelectState<Vec<ProfileOption>>>,
    focus_handle: FocusHandle,
    busy: bool,
    /// Otvorený súborový dialóg alebo otázka na prepísanie; ďalší prevod sa vtedy nespustí.
    dialog_open: bool,
    /// Naposledy prevádzané súbory (pre „Konvertovať znova“ a náhľad v editore).
    last_files: Vec<PathBuf>,
    /// Výsledky posledného prevodu, v poradí vstupných súborov.
    results: Vec<(PathBuf, Result<ConvertReport, String>)>,
    /// Veličiny z XML, ktoré aktuálny profil nezapisuje.
    unused: Vec<TagInfo>,
    _subscriptions: Vec<Subscription>,
}

impl EventEmitter<ConverterEvent> for ConverterView {}

impl ConverterView {
    pub fn new(library: Entity<Library>, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let (options, current) = {
            let lib = library.read(cx);
            (profile_options(lib), SharedString::from(lib.current().id.clone()))
        };
        let profile_select = cx.new(|cx| {
            let mut state = SelectState::new(options, None, window, cx);
            state.set_selected_value(&current, window, cx);
            state
        });

        let subscriptions = vec![
            cx.subscribe_in(&profile_select, window, |this, _, event, _, cx| {
                let SelectEvent::Confirm(Some(id)) = event else { return };
                this.library.update(cx, |lib, cx| {
                    lib.select(id);
                    cx.notify();
                });
            }),
            cx.observe_in(&library, window, |this, library, window, cx| {
                let (options, current) = {
                    let lib = library.read(cx);
                    (profile_options(lib), SharedString::from(lib.current().id.clone()))
                };
                this.profile_select.update(cx, |state, cx| {
                    state.set_items(options, window, cx);
                    state.set_selected_value(&current, window, cx);
                });
                // Nepoužité veličiny platia pre profil v stave pri prevode; po každej
                // zmene profilov (výber, uloženie, zmazanie, import) už nemusia sedieť.
                this.unused.clear();
                cx.notify();
            }),
        ];

        Self {
            library,
            profile_select,
            focus_handle: cx.focus_handle(),
            busy: false,
            dialog_open: false,
            last_files: Vec::new(),
            results: Vec::new(),
            unused: Vec::new(),
            _subscriptions: subscriptions,
        }
    }

    #[cfg(test)]
    pub fn unused(&self) -> &[TagInfo] {
        &self.unused
    }

    pub fn last_files(&self) -> &[PathBuf] {
        &self.last_files
    }

    pub fn focus(&self, window: &mut Window, cx: &mut App) {
        window.focus(&self.focus_handle, cx);
    }

    fn pick_files(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        if self.busy || self.dialog_open {
            return;
        }
        self.dialog_open = true;
        let picked = file_dialogs::pick_xml_files(window);
        cx.spawn_in(window, async move |this, cx| {
            let paths = picked.await;
            this.update_in(cx, |this, window, cx| {
                this.dialog_open = false;
                this.convert(paths, window, cx)
            })
        })
        .detach();
    }

    /// Prevedie súbory podľa aktuálneho profilu. Pri jednom súbore sa pýta
    /// na názov výstupu, pri viacerých na priečinok.
    pub fn convert(&mut self, paths: Vec<PathBuf>, window: &mut Window, cx: &mut Context<Self>) {
        if paths.is_empty() || self.busy || self.dialog_open {
            return;
        }
        self.dialog_open = true;
        let profile = self.library.read(cx).current().clone();
        let destination = if let [single] = paths.as_slice() {
            Destination::File(Box::pin(file_dialogs::save_csv(
                window,
                &conversion::output_path(single, &profile, None),
            )))
        } else {
            Destination::Dir(Box::pin(file_dialogs::pick_output_dir(window, paths[0].parent())))
        };

        cx.spawn_in(window, async move |this, cx| {
            // Kam uložiť; `None`, ak používateľ dialóg zrušil.
            let jobs: Option<Vec<(PathBuf, PathBuf)>> = match destination {
                Destination::File(save) => save.await.map(|output| vec![(paths[0].clone(), output)]),
                Destination::Dir(pick) => match pick.await {
                    None => None,
                    Some(dir) => {
                        let jobs: Vec<_> = paths
                            .iter()
                            .map(|p| (p.clone(), conversion::output_path(p, &profile, Some(&dir))))
                            .collect();
                        // Pri jednom súbore sa na prepísanie pýta systémový dialóg, tu to musíme spraviť sami.
                        let existing: Vec<&Path> =
                            jobs.iter().map(|(_, o)| o.as_path()).filter(|o| o.exists()).collect();
                        let confirmed = existing.is_empty() || {
                            let answer = cx.prompt(
                                PromptLevel::Warning,
                                "Súbory už existujú",
                                Some(&overwrite_message(&existing)),
                                &[PromptButton::new("Prepísať"), PromptButton::cancel("Zrušiť")],
                            );
                            matches!(answer.await, Ok(0))
                        };
                        confirmed.then_some(jobs)
                    }
                },
            };

            let started = this.update(cx, |this, cx| {
                this.dialog_open = false;
                if jobs.is_some() {
                    this.busy = true;
                    this.last_files = paths;
                }
                cx.notify();
            });
            let (Some(jobs), Ok(())) = (jobs, started) else { return Ok(()) };
            let profile_id = profile.id.clone();
            let batch = cx.background_spawn(async move { conversion::convert_batch(&jobs, &profile) }).await;
            this.update(cx, |this, cx| this.finish(&profile_id, batch, cx))
        })
        .detach();
    }

    /// Zobrazí výsledky prevodu profilom `profile_id`.
    pub(crate) fn finish(&mut self, profile_id: &str, batch: Batch, cx: &mut Context<Self>) {
        let library = self.library.read(cx);
        // Ak sa profil počas prevodu zmenil, nepoužité veličiny k aktuálnemu nepatria.
        self.unused = if library.current().id == profile_id {
            batch.unused_tags.into_iter().filter(|t| !library.is_dismissed(profile_id, &t.tag)).collect()
        } else {
            Vec::new()
        };
        self.results = batch.files;
        self.busy = false;
        cx.notify();
    }

    fn convert_again(&mut self, window: &mut Window, cx: &mut Context<Self>) {
        self.convert(self.last_files.clone(), window, cx);
    }

    fn edit_profile(&mut self, _: &ClickEvent, _: &mut Window, cx: &mut Context<Self>) {
        cx.emit(ConverterEvent::EditProfile { draft: None });
    }

    /// Otvorí editor s novými stĺpcami pre nepoužité veličiny.
    fn add_unused_columns(&mut self, _: &ClickEvent, _: &mut Window, cx: &mut Context<Self>) {
        let mut draft = self.library.read(cx).current().clone();
        draft.insert_before_gps(self.unused.iter().map(|t| Column::measure(&t.tag, &t.units)));
        cx.emit(ConverterEvent::EditProfile { draft: Some(draft) });
    }

    fn ignore_unused(&mut self, _: &ClickEvent, window: &mut Window, cx: &mut Context<Self>) {
        let tags = self.unused.iter().map(|t| t.tag.clone()).collect();
        let result = self.library.update(cx, |lib, cx| {
            let result = lib.ignore_tags(tags);
            // Bez zmeny nenotifikujeme: pozorovatelia by zahodili svoj stav.
            if result.is_ok() {
                cx.notify();
            }
            result
        });
        match result {
            Ok(()) => self.unused.clear(),
            Err(e) => ui::show_error(window, cx, "Nastavenie sa nedá uložiť", e.to_string()),
        }
        cx.notify();
    }

    fn render_header(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        ui::header(cx)
            .child(
                h_flex()
                    .gap_2()
                    .child(
                        div()
                            .size(px(26.))
                            .rounded(theme.radius)
                            .bg(theme.primary)
                            .flex()
                            .items_center()
                            .justify_center()
                            .child(
                                Icon::new(Lucide::FileSpreadsheet).size(px(15.)).text_color(theme.primary_foreground),
                            ),
                    )
                    .child(div().text_sm().font_semibold().child("XML → CSV")),
            )
            .child(div().flex_1())
            .child(div().text_sm().text_color(theme.muted_foreground).child("Profil"))
            // Select sa roztiahne na výšku rodiča; obal ho drží v strede hlavičky.
            .child(div().w(px(200.)).child(Select::new(&self.profile_select).small()))
            .child(
                Button::new("open-editor")
                    .ghost()
                    .small()
                    .icon(IconName::Settings2)
                    .tooltip("Upraviť profil")
                    .on_click(cx.listener(Self::edit_profile)),
            )
    }

    fn render_drop_zone(&self, cx: &mut Context<Self>) -> impl IntoElement {
        let theme = cx.theme();
        let content = if self.busy {
            v_flex()
                .items_center()
                .gap_3()
                .child(Spinner::new().large().color(theme.primary))
                .child(div().text_sm().font_medium().child("Konvertujem…"))
        } else {
            v_flex()
                .items_center()
                .child(
                    ui::icon_badge(Lucide::FileUp, 48., theme.primary, theme.background)
                        .border_1()
                        .border_color(theme.border)
                        .shadow_xs(),
                )
                .child(div().mt_4().text_base().font_semibold().child("Pretiahni sem XML súbory"))
                .child(div().mt_1().text_sm().text_color(theme.muted_foreground).child("alebo klikni a vyber"))
        };
        let (hover_bg, hover_border) = (theme.muted, theme.primary.opacity(0.35));
        // Keď sú pod ňou výsledky, zóna sa zmenší, aby nezaberala celé okno.
        let height = if self.results.is_empty() { 240. } else { 168. };
        div()
            .id("drop")
            .test_support()
            .flex()
            .flex_col()
            .items_center()
            .justify_center()
            .min_h(px(height))
            .rounded(theme.radius_lg)
            .border_1()
            .border_dashed()
            .border_color(theme.input)
            .bg(theme.muted.opacity(0.45))
            .child(content)
            .when(!self.busy, |d| {
                d.cursor_pointer()
                    .hover(move |s| s.bg(hover_bg).border_color(hover_border))
                    .drag_over::<ExternalPaths>(|s, _, _, cx| {
                        s.bg(cx.theme().drop_target).border_color(cx.theme().drag_border)
                    })
                    .on_click(cx.listener(|this, _, window, cx| this.pick_files(window, cx)))
            })
    }

    fn render_unused_notice(&self, cx: &mut Context<Self>) -> Option<impl IntoElement> {
        if self.unused.is_empty() {
            return None;
        }
        let labels = self.unused.iter().map(|t| known_tags::label(&t.tag)).collect::<Vec<_>>().join(", ");
        Some(
            Notice::new(
                v_flex()
                    .gap_0p5()
                    .child(div().font_medium().child("V súbore sú aj veličiny, ktoré sa do CSV nezapisujú"))
                    .child(div().text_color(cx.theme().muted_foreground).child(labels)),
            )
            .action(
                Button::new("ignore-unused")
                    .ghost()
                    .small()
                    .label("Ignorovať")
                    .on_click(cx.listener(Self::ignore_unused)),
            )
            .action(
                Button::new("add-unused")
                    .primary()
                    .small()
                    .label("Pridať do CSV")
                    .on_click(cx.listener(Self::add_unused_columns)),
            ),
        )
    }

    fn render_results(&self, cx: &mut Context<Self>) -> Option<impl IntoElement> {
        if self.results.is_empty() {
            return None;
        }
        let rows: Vec<_> =
            self.results.iter().enumerate().map(|(ix, (input, result))| render_result(ix, input, result, cx)).collect();
        let again = Button::new("again")
            .ghost()
            .xsmall()
            .icon(IconName::RefreshCw)
            .label("Konvertovať znova")
            .disabled(self.busy)
            .on_click(cx.listener(|this, _, window, cx| this.convert_again(window, cx)));
        Some(ui::section("Výsledok", Some(again.into_any_element())).child(ui::framed(cx).children(rows)))
    }
}

/// Kam uložiť výsledok: otvorený dialóg na súbor alebo na priečinok.
enum Destination {
    File(Pin<Box<dyn Future<Output = Option<PathBuf>>>>),
    Dir(Pin<Box<dyn Future<Output = Option<PathBuf>>>>),
}

fn overwrite_message(existing: &[&Path]) -> String {
    const SHOWN: usize = 8;
    let mut lines: Vec<String> = existing.iter().take(SHOWN).map(|p| format!("• {}", file_name(p))).collect();
    if existing.len() > SHOWN {
        lines.push(format!("… a ďalšie ({})", existing.len() - SHOWN));
    }
    let head = if existing.len() == 1 { "Tento súbor už existuje" } else { "Tieto súbory už existujú" };
    format!("{head}:\n\n{}\n\nPrepísať?", lines.join("\n"))
}

fn file_name(p: &Path) -> String {
    p.file_name().map(|n| n.to_string_lossy().into_owned()).unwrap_or_else(|| p.display().to_string())
}

fn render_result(ix: usize, input: &Path, result: &Result<ConvertReport, String>, cx: &App) -> impl IntoElement {
    let theme = cx.theme();
    let (icon, color) = match result {
        Ok(_) => (IconName::CircleCheck, theme.green),
        Err(_) => (IconName::CircleX, theme.danger),
    };
    let title = h_flex().gap_1p5().text_sm().font_medium().child(div().truncate().child(file_name(input)));
    let (title, detail, action) = match result {
        Ok(r) => {
            let mut detail = h_flex()
                .gap_1()
                .text_xs()
                .text_color(theme.muted_foreground)
                .child(format!("{} riadkov · {} bodov preskočených", r.rows, r.skipped));
            if r.missing > 0 {
                detail = detail
                    .child("·")
                    .child(div().text_color(theme.warning).child(format!("{} chýbajúcich hodnôt", r.missing)));
            }
            let output = r.output.clone();
            let reveal = Button::new(("reveal", ix))
                .ghost()
                .xsmall()
                .icon(IconName::FolderOpen)
                .label("Zobraziť v priečinku")
                .on_click(move |_, _, cx| cx.reveal_path(&output));
            let title = title
                .child(Icon::new(IconName::ArrowRight).xsmall().text_color(theme.muted_foreground))
                .child(div().truncate().child(file_name(&r.output)));
            (title, detail, Some(reveal))
        }
        Err(e) => (title, h_flex().text_xs().text_color(theme.danger).child(e.clone()), None),
    };

    h_flex()
        .id(("result", ix))
        .gap_3()
        .px_4()
        .py_3()
        .when(ix > 0, |d| d.border_t_1().border_color(theme.border))
        .child(Icon::new(icon).size(px(18.)).text_color(color))
        .child(v_flex().flex_1().min_w_0().gap_0p5().child(title).child(detail))
        .children(action)
}

impl Focusable for ConverterView {
    fn focus_handle(&self, _: &App) -> FocusHandle {
        self.focus_handle.clone()
    }
}

impl Render for ConverterView {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        v_flex()
            .size_full()
            .track_focus(&self.focus_handle)
            .child(self.render_header(cx))
            .child(
                div().id("converter-scroll").flex_1().min_h_0().overflow_y_scroll().child(
                    v_flex()
                        .w_full()
                        .max_w(px(680.))
                        .mx_auto()
                        .px_5()
                        .py_6()
                        .gap_6()
                        .child(self.render_drop_zone(cx))
                        .children(self.render_unused_notice(cx))
                        .children(self.render_results(cx)),
                ),
            )
            .child(
                div()
                    .flex_none()
                    .py_2()
                    .text_center()
                    .text_xs()
                    .text_color(cx.theme().muted_foreground.opacity(0.7))
                    .child(concat!("v", env!("CARGO_PKG_VERSION"))),
            )
    }
}
