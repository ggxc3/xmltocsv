//! Koreňový view okna: prepína medzi obrazovkou prevodu a editorom profilu
//! a rozdeľuje súbory pretiahnuté do okna.

use std::path::PathBuf;

use gpui_kit::component::{ActiveTheme, WindowExt, v_flex};
use gpui_kit::*;
use xmltocsv_core::conversion::is_xml;
use xmltocsv_core::library::Library;
use xmltocsv_core::profile::Profile;
use xmltocsv_core::settings::DataDir;

use crate::converter::{ConverterEvent, ConverterView};
use crate::editor::{EditorEvent, EditorView};

pub struct Workspace {
    library: Entity<Library>,
    converter: Entity<ConverterView>,
    editor: Option<OpenEditor>,
    /// Súbor pre náhľad v editore; pamätá sa medzi otvoreniami editora.
    preview_file: Option<PathBuf>,
    _subscription: Subscription,
}

/// Otvorený editor a odber jeho udalostí; zaniknú spolu.
struct OpenEditor {
    view: Entity<EditorView>,
    _subscription: Subscription,
}

impl Workspace {
    pub fn new(data: DataDir, window: &mut Window, cx: &mut Context<Self>) -> Self {
        let (library, load_error) = Library::load(data);
        let library = cx.new(|_| library);
        let converter = cx.new(|cx| ConverterView::new(library.clone(), window, cx));
        let subscription = cx.subscribe_in(&converter, window, |this, _, event, window, cx| match event {
            ConverterEvent::EditProfile { draft } => this.open_editor(draft.clone(), window, cx),
        });

        if let Some(error) = load_error {
            crate::ui::show_error(window, cx, "Profily sa nedajú načítať", error.to_string());
        }

        Self { library, converter, editor: None, preview_file: None, _subscription: subscription }
    }

    #[cfg(test)]
    pub fn library(&self) -> &Entity<Library> {
        &self.library
    }

    #[cfg(test)]
    pub fn converter(&self) -> &Entity<ConverterView> {
        &self.converter
    }

    #[cfg(test)]
    pub fn editor(&self) -> Option<&Entity<EditorView>> {
        self.editor.as_ref().map(|e| &e.view)
    }

    /// Otvorí editor aktuálneho profilu; `draft` sú už rozpracované zmeny.
    fn open_editor(&mut self, draft: Option<Profile>, window: &mut Window, cx: &mut Context<Self>) {
        if self.preview_file.is_none() {
            self.preview_file = self.converter.read(cx).last_files().first().cloned();
        }
        let library = self.library.clone();
        let preview_file = self.preview_file.clone();
        let view = cx.new(|cx| EditorView::new(library, draft, preview_file, window, cx));
        let subscription = cx.subscribe_in(&view, window, |this, editor, event, window, cx| match event {
            EditorEvent::Close => {
                this.preview_file = editor.read(cx).preview_file().map(Into::into);
                this.editor = None;
                this.converter.update(cx, |c, cx| c.focus(window, cx));
                cx.notify();
            }
        });
        self.editor = Some(OpenEditor { view, _subscription: subscription });
        cx.notify();
    }

    fn on_drop(&mut self, paths: &ExternalPaths, window: &mut Window, cx: &mut Context<Self>) {
        let xml: Vec<PathBuf> = paths.paths().iter().filter(|p| is_xml(p)).cloned().collect();
        if xml.is_empty() {
            window.push_notification("Podporované sú iba XML súbory.", cx);
            return;
        }
        match &self.editor {
            Some(editor) => editor.view.update(cx, |e, cx| e.load_preview(xml[0].clone(), window, cx)),
            None => self.converter.update(cx, |c, cx| c.convert(xml, window, cx)),
        }
    }
}

impl Render for Workspace {
    fn render(&mut self, _: &mut Window, cx: &mut Context<Self>) -> impl IntoElement {
        let content = match &self.editor {
            Some(editor) => editor.view.clone().into_any_element(),
            None => self.converter.clone().into_any_element(),
        };
        v_flex()
            .size_full()
            .bg(cx.theme().background)
            .text_color(cx.theme().foreground)
            .on_drop(cx.listener(|this, paths: &ExternalPaths, window, cx| this.on_drop(paths, window, cx)))
            .child(content)
    }
}
