//! Spoločné vizuálne prvky aplikácie: hlavička okna, sekcie, upozornenie.
//!
//! Vzhľad je plochý: biela plocha, sekcie oddelené medzerou a tenkými
//! čiarami, farba iba tam, kde nesie význam (primárna akcia, stav).

use gpui_kit::component::button::{Button, ButtonCustomVariant, ButtonVariants};
use gpui_kit::component::{ActiveTheme, Icon, IconName, Sizable, StyledExt, Theme, ThemeMode, h_flex, v_flex};
use gpui_kit::prelude::FluentBuilder as _;
use gpui_kit::*;

/// Výška hlavičky obrazovky (prevod aj editor majú rovnakú).
pub const HEADER_HEIGHT: f32 = 52.;

/// Pôvodná aplikácia mala iba svetlý vzhľad.
pub fn init_theme(cx: &mut App) {
    Theme::change(ThemeMode::Light, None, cx);
}

/// Hlavička obrazovky s tenkou čiarou pod ňou.
pub fn header(cx: &App) -> Div {
    h_flex().flex_none().h(px(HEADER_HEIGHT)).px_5().gap_3().border_b_1().border_color(cx.theme().border)
}

/// Sekcia obsahu: nadpis (s voliteľným doplnkom vpravo) a pod ním obsah.
pub fn section(title: impl Into<SharedString>, trailing: Option<AnyElement>) -> Div {
    v_flex().gap_3().child(
        h_flex()
            .min_h(px(24.))
            .gap_2()
            .child(div().flex_1().text_sm().font_semibold().child(title.into()))
            .children(trailing),
    )
}

/// Drobný sivý text (pomocné popisy, metadáta).
pub fn hint(text: impl Into<SharedString>, cx: &App) -> Div {
    div().text_xs().text_color(cx.theme().muted_foreground).child(text.into())
}

/// Zaoblený rámček so zoznamom alebo tabuľkou.
pub fn framed(cx: &App) -> Div {
    v_flex().rounded(cx.theme().radius_lg).border_1().border_color(cx.theme().border).overflow_hidden()
}

/// Kruhový podklad pod ikonou.
pub fn icon_badge(icon: impl Into<Icon>, size: f32, fg: Hsla, bg: Hsla) -> Div {
    div()
        .flex_none()
        .size(px(size))
        .rounded_full()
        .flex()
        .items_center()
        .justify_center()
        .bg(bg)
        .child(icon.into().size(px(size * 0.5)).text_color(fg))
}

/// Nenápadné ikonové tlačidlo, ktoré pri prejdení myšou zčervená (mazanie).
pub fn quiet_danger(id: impl Into<ElementId>, icon: impl Into<Icon>, cx: &App) -> Button {
    let theme = cx.theme();
    Button::new(id).xsmall().icon(icon.into()).custom(
        ButtonCustomVariant::new(cx)
            .foreground(theme.muted_foreground)
            .hover_foreground(theme.danger)
            .hover(theme.danger.opacity(0.1))
            .active(theme.danger.opacity(0.16)),
    )
}

/// Informačný pruh s ikonou, textom a voliteľnými tlačidlami.
#[derive(IntoElement)]
pub struct Notice {
    body: AnyElement,
    actions: Vec<AnyElement>,
    subtle: bool,
}

impl Notice {
    pub fn new(body: impl IntoElement) -> Self {
        Self { body: body.into_any_element(), actions: Vec::new(), subtle: false }
    }

    /// Nenápadná sivá verzia (informácia, nie výzva na akciu).
    pub fn subtle(mut self) -> Self {
        self.subtle = true;
        self
    }

    pub fn action(mut self, action: impl IntoElement) -> Self {
        self.actions.push(action.into_any_element());
        self
    }
}

impl RenderOnce for Notice {
    fn render(self, _: &mut Window, cx: &mut App) -> impl IntoElement {
        let theme = cx.theme();
        let (bg, border, icon) = if self.subtle {
            (theme.muted.opacity(0.6), theme.transparent, theme.muted_foreground)
        } else {
            (theme.blue.opacity(0.06), theme.blue.opacity(0.22), theme.blue)
        };
        h_flex()
            .gap_3()
            .px_4()
            .py_3()
            .rounded(theme.radius_lg)
            .bg(bg)
            .border_1()
            .border_color(border)
            .text_sm()
            .child(Icon::new(IconName::Info).small().text_color(icon))
            .child(div().flex_1().min_w_0().child(self.body))
            .when(!self.actions.is_empty(), |d| d.child(h_flex().flex_none().gap_2().children(self.actions)))
    }
}

/// Chybové hlásenie v natívnom dialógu.
pub fn show_error(window: &mut Window, cx: &mut App, title: &str, message: String) {
    let answer = window.prompt(PromptLevel::Critical, title, Some(&message), &[PromptButton::cancel("OK")], cx);
    // Tlačidlo typu „cancel“ povolí zavretie cez Esc a krížik aj na Windows.
    // Odpoveď nás nezaujíma, ale prijímač musí žiť, kým sa dialóg nezavrie:
    // na Windows zahodenie prijímača dialóg okamžite zruší.
    cx.foreground_executor()
        .spawn(async move {
            answer.await.ok();
        })
        .detach();
}
