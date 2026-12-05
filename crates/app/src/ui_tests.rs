//! UI integračné testy: skutočné okno (headless), kliky a písanie cez GPUI Kit.

use std::path::{Path, PathBuf};

use gpui_kit::test::TestWindowExt;
use gpui_kit::{
    AnyWindowHandle, AppContext as _, Bounds, Entity, TestAppContext, WindowBounds, WindowOptions, px, size,
};
use xmltocsv_core::conversion::convert_batch;
use xmltocsv_core::profile::{BUILTIN_ID, Source, builtin};
use xmltocsv_core::settings::DataDir;

use crate::workspace::Workspace;

fn fixture() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../core/tests/fixtures/Jedynka.XML")
}

struct TempDir(PathBuf);

impl TempDir {
    fn new(name: &str) -> Self {
        let dir = std::env::temp_dir().join(format!("xmltocsv-ui-{name}-{}", std::process::id()));
        let _ = std::fs::remove_dir_all(&dir);
        std::fs::create_dir_all(&dir).unwrap();
        Self(dir)
    }
}

impl Drop for TempDir {
    fn drop(&mut self) {
        let _ = std::fs::remove_dir_all(&self.0);
    }
}

fn open(cx: &mut TestAppContext, data: &Path) -> (AnyWindowHandle, Entity<Workspace>) {
    cx.update(gpui_kit::init);
    let data = DataDir::new(data);
    cx.update(|cx| {
        let options = WindowOptions {
            window_bounds: Some(WindowBounds::Windowed(Bounds::new(Default::default(), size(px(1100.), px(2400.))))),
            ..Default::default()
        };
        gpui_kit::open_window(options, cx, |window, cx| cx.new(|cx| Workspace::new(data, window, cx)))
            .expect("testovacie okno")
    })
}

#[gpui_kit::test]
fn edits_builtin_profile_and_saves_it_as_copy(cx: &mut TestAppContext) {
    let tmp = TempDir::new("edit");
    let (handle, workspace) = open(cx, &tmp.0);

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find("drop").visible());
        window.click("open-editor", cx);
    })
    .unwrap();
    let editor = cx.update(|cx| workspace.read(cx).editor().cloned()).expect("editor sa otvoril");

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        // Prvý stĺpec premenujeme, druhému zapneme Min/Avg/Max, prvý posunieme nadol.
        window.click(("col-name", 0u64), cx);
        window.press("secondary-a", cx);
        window.input("Dátum merania", cx);
        window.click(("triple", 1u64), cx);
        window.click(("down", 0u64), cx);
        window.click("add-column", cx);
    })
    .unwrap();

    cx.update(|cx| {
        let editor = editor.read(cx);
        assert!(editor.is_dirty());
        let cols = &editor.draft().columns;
        assert_eq!(cols.len(), builtin().columns.len() + 1);
        assert_eq!(cols[0].name, "TimeStamp");
        assert!(cols[0].triple, "druhý stĺpec (po presune prvý) má zapnuté Min/Avg/Max");
        assert_eq!(cols[1].name, "Dátum merania");
        assert_eq!(cols.last().unwrap().source, Source::Constant { value: String::new() });
    });

    // Prázdny pridaný stĺpec (kľúč 18) odstránime, inak by profil neprešiel validáciou.
    cx.update_window(handle, |_, window, cx| window.click(("delete", 18u64), cx)).unwrap();
    cx.update_window(handle, |_, window, cx| window.click("save", cx)).unwrap();
    cx.run_until_parked();

    cx.update(|cx| {
        let ws = workspace.read(cx);
        assert!(ws.editor().is_none(), "po uložení sa editor zavrie");
        let lib = ws.library().read(cx);
        let current = lib.current();
        assert_ne!(current.id, BUILTIN_ID);
        assert_eq!(current.name, "MPX (upravený)");
        assert_eq!(current.columns[1].name, "Dátum merania");
        assert_eq!(lib.profiles().len(), 2);
    });
    assert_eq!(std::fs::read_dir(tmp.0.join("profiles")).unwrap().count(), 1);
}

#[gpui_kit::test]
fn invalid_profile_is_not_saved(cx: &mut TestAppContext) {
    let tmp = TempDir::new("invalid");
    let (handle, workspace) = open(cx, &tmp.0);
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.click("open-editor", cx);
    })
    .unwrap();
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.click("add-column", cx);
        window.click("save", cx);
    })
    .unwrap();
    cx.run_until_parked();
    cx.update(|cx| {
        let ws = workspace.read(cx);
        assert!(ws.editor().is_some(), "neplatný profil sa neuloží, editor zostáva otvorený");
        assert_eq!(ws.library().read(cx).profiles().len(), 1);
    });
}

/// Prevod profilom bez AM Depth: AMDEPTH je nepoužitá veličina.
fn convert_without_am_depth(cx: &mut TestAppContext, workspace: &Entity<Workspace>, out_dir: &Path) {
    let mut without_am = builtin();
    without_am.columns.retain(|c| c.name != "AM Depth");
    let batch = convert_batch(&[(fixture(), out_dir.join("out.csv"))], &without_am);
    let converter = cx.update(|cx| workspace.read(cx).converter().clone());
    cx.update(|cx| converter.update(cx, |c, cx| c.finish(&without_am.id, batch, cx)));
    assert_eq!(cx.update(|cx| converter.read(cx).unused().len()), 1);
}

#[gpui_kit::test]
fn unused_tags_open_editor_with_new_columns(cx: &mut TestAppContext) {
    let tmp = TempDir::new("unused-add");
    let (handle, workspace) = open(cx, &tmp.0);
    convert_without_am_depth(cx, &workspace, &tmp.0);

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert!(window.find(("reveal", 0usize)).visible(), "úspešný výsledok má tlačidlo Zobraziť v priečinku");
        window.click("add-unused", cx);
    })
    .unwrap();
    cx.update(|cx| {
        let editor = workspace.read(cx).editor().cloned().expect("editor s pridaným stĺpcom");
        let editor = editor.read(cx);
        assert!(editor.is_dirty());
        let cols = &editor.draft().columns;
        assert_eq!(cols.len(), builtin().columns.len() + 1);
        let gps = cols.iter().position(|c| c.name == "GPS Longitude").unwrap();
        assert_eq!(cols[gps - 1].source, Source::Measure { tag: "AMDEPTH".into() });
        assert!(cols[gps - 1].triple);
    });

    // Po uložení profilu už upozornenie na nepoužité veličiny neplatí.
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.click("save", cx);
        window.render_frame(cx);
        assert!(window.try_find("add-unused").is_none(), "upozornenie po uložení zmizlo");
    })
    .unwrap();
    cx.update(|cx| assert!(workspace.read(cx).converter().read(cx).unused().is_empty()));
}

#[gpui_kit::test]
fn ignored_unused_tags_are_remembered_for_builtin_profile(cx: &mut TestAppContext) {
    let tmp = TempDir::new("unused-ignore");
    let (handle, workspace) = open(cx, &tmp.0);
    convert_without_am_depth(cx, &workspace, &tmp.0);

    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.click("ignore-unused", cx);
        window.render_frame(cx);
        assert!(window.try_find("ignore-unused").is_none(), "upozornenie zmizlo");
    })
    .unwrap();
    cx.update(|cx| {
        let ws = workspace.read(cx);
        assert!(ws.converter().read(cx).unused().is_empty());
        assert!(ws.library().read(cx).is_dismissed(BUILTIN_ID, "AMDEPTH"));
    });
    // Odmietnutie prežije reštart.
    let settings = std::fs::read_to_string(tmp.0.join("settings.json")).unwrap();
    assert!(settings.contains("AMDEPTH"));
}

#[gpui_kit::test]
fn preview_shows_first_rows_of_dropped_xml(cx: &mut TestAppContext) {
    let tmp = TempDir::new("preview");
    let (handle, workspace) = open(cx, &tmp.0);
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        window.click("open-editor", cx);
    })
    .unwrap();
    let editor = cx.update(|cx| workspace.read(cx).editor().cloned()).unwrap();
    cx.update_window(handle, |_, window, cx| editor.update(cx, |e, cx| e.load_preview(fixture(), window, cx))).unwrap();
    cx.run_until_parked();
    assert_eq!(cx.update(|cx| editor.read(cx).preview_state()), Some("loaded"));
    cx.update_window(handle, |_, window, cx| {
        window.render_frame(cx);
        assert_eq!(window.find("preview-meta").label(), Some("42 stĺpcov · prvé 3 riadky z 642"));
    })
    .unwrap();
    cx.update(|cx| assert_eq!(editor.read(cx).preview_file(), Some(fixture().as_path())));
}
