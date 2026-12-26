//! AppKit on the main thread, filesystem operations on workers.
use crate::{
    human, outputs,
    review::{self, Item, List, Preview},
};
use dispatch2::DispatchQueue;
use objc2::{
    define_class, msg_send, rc::Retained, runtime::ProtocolObject, sel, DefinedClass,
    MainThreadOnly,
};
use objc2_app_kit::*;
use objc2_foundation::{
    ns_string, MainThreadMarker, NSNotification, NSObject, NSObjectProtocol, NSPoint, NSRect,
    NSSize, NSString, NSUserDefaults,
};
use std::{
    cell::{Cell, OnceCell, RefCell},
    collections::BTreeSet,
    path::PathBuf,
    sync::Arc,
};

mod view;
const DAYS: [u64; 6] = [1, 7, 14, 30, 60, 90];
const PAGES: [Option<List>; 4] = [
    None,
    Some(List::Outputs),
    Some(List::Generated),
    Some(List::Orphans),
];
const PAGE_SIZE: usize = 40;

#[derive(Default)]
struct Model {
    preview: Option<Arc<Preview>>,
    page: Option<List>,
    files: Vec<Item>,
    selected: BTreeSet<usize>,
    offset: usize,
    busy: bool,
    backup: Option<PathBuf>,
    days: u64,
    en: bool,
    extras: bool,
    error: Option<String>,
}

impl Model {
    fn tr<'a>(&self, es: &'a str, en: &'a str) -> &'a str {
        if self.en {
            en
        } else {
            es
        }
    }

    fn rows(&self) -> usize {
        if self.page.is_some() {
            self.files.len()
        } else {
            self.preview.as_ref().map_or(0, |p| p.scan.categories.len())
        }
    }

    fn size(&self, index: usize) -> u64 {
        if self.page.is_some() {
            self.files[index].bytes
        } else {
            self.preview.as_ref().unwrap().scan.categories[index].bytes
        }
    }

    fn selected_size(&self) -> u64 {
        self.selected.iter().map(|&i| self.size(i)).sum()
    }

    fn recommended(&self) -> BTreeSet<usize> {
        match self.preview.as_deref() {
            Some(p) => p
                .scan
                .categories
                .iter()
                .enumerate()
                .filter(|(_, c)| c.bytes > 0 && c.recommended)
                .map(|(i, _)| i)
                .collect(),
            None => BTreeSet::new(),
        }
    }

    fn category_name<'a>(&self, category: &'a crate::engine::Category) -> &'a str {
        if self.en {
            return &category.name;
        }
        match category.key.as_str() {
            "media" => "Medios temporales",
            "oldVersions" => "Versiones anteriores",
            "images" => "Imágenes en conversaciones",
            "codexWork" => "Borradores de Codex",
            _ => &category.name,
        }
    }
}

#[derive(Default)]
struct Controller {
    window: OnceCell<Retained<NSWindow>>,
    model: RefCell<Model>,
    writing: Cell<bool>,
    footer: RefCell<Option<Retained<NSView>>>,
    scroll: RefCell<Option<Retained<NSScrollView>>>,
}

enum Loaded {
    Scan(Preview),
    Files(Vec<Item>),
}

thread_local! {
    static CONTROLLER: OnceCell<Retained<Delegate>> = const { OnceCell::new() };
}

fn on_main(work: impl FnOnce(&Delegate) + Send + 'static) {
    DispatchQueue::main().exec_async(move || {
        CONTROLLER.with(|slot| {
            if let Some(delegate) = slot.get() {
                work(delegate);
            }
        });
    });
}

define_class!(
    // SAFETY: all UI state lives on the main thread. NSObject has no extra invariants.
    #[unsafe(super = NSObject)]
    #[thread_kind = MainThreadOnly]
    #[ivars = Controller]
    struct Delegate;

    unsafe impl NSObjectProtocol for Delegate {}
    unsafe impl NSApplicationDelegate for Delegate {
        #[unsafe(method(applicationDidFinishLaunching:))]
        fn launch(&self, _: &NSNotification) {
            self.setup();
        }
        #[unsafe(method(applicationShouldTerminateAfterLastWindowClosed:))]
        fn after_close(&self, _: &NSApplication) -> bool { true }

        #[unsafe(method(applicationShouldTerminate:))]
        fn can_quit(&self, _: &NSApplication) -> NSApplicationTerminateReply {
            if self.ivars().writing.get() { NSApplicationTerminateReply::TerminateCancel }
            else { NSApplicationTerminateReply::TerminateNow }
        }
    }

    unsafe impl NSWindowDelegate for Delegate {
        #[unsafe(method(windowShouldClose:))]
        fn close(&self, _: &NSWindow) -> bool { !self.ivars().writing.get() }
        #[unsafe(method(windowDidEndLiveResize:))]
        fn resized(&self, _: &NSNotification) { self.render(true); }
        #[unsafe(method(windowDidEnterFullScreen:))]
        fn entered(&self, _: &NSNotification) { self.render(true); }
        #[unsafe(method(windowDidExitFullScreen:))]
        fn exited(&self, _: &NSNotification) { self.render(true); }
    }

    impl Delegate {
        #[unsafe(method(choosePage:))]
        fn navigate(&self, sender: &NSButton) {
            let page = PAGES[sender.tag() as usize];
            if self.ivars().model.borrow().page != page { self.load(page); }
        }

        #[unsafe(method(refresh:))]
        fn refresh(&self, _: &NSButton) {
            let page = self.ivars().model.borrow().page;
            self.load(page);
        }

        #[unsafe(method(includeExtras:))]
        fn toggle_extras(&self, sender: &NSButton) {
            let extras = sender.state() == 1;
            NSUserDefaults::standardUserDefaults().setBool_forKey(extras, ns_string!("extras"));
            self.ivars().model.borrow_mut().extras = extras;
            self.load(None);
        }

        #[unsafe(method(changeDays:))]
        fn days(&self, sender: &NSPopUpButton) {
            let days = DAYS[sender.indexOfSelectedItem() as usize];
            NSUserDefaults::standardUserDefaults().setInteger_forKey(days as isize, ns_string!("days"));
            self.ivars().model.borrow_mut().days = days;
            self.load(None);
        }

        #[unsafe(method(language:))]
        fn language(&self, _: &NSButton) {
            let en = !self.ivars().model.borrow().en;
            NSUserDefaults::standardUserDefaults().setBool_forKey(en, ns_string!("english"));
            self.ivars().model.borrow_mut().en = en;
            self.render(true);
        }

        #[unsafe(method(pickBackup:))]
        fn backup(&self, _: &NSButton) {
            let selected = self.ivars().model.borrow().backup.is_some();
            let path = if selected { None } else {
                let panel = NSOpenPanel::openPanel(self.mtm());
                panel.setCanChooseDirectories(true);
                panel.setCanCreateDirectories(true);
                panel.setCanChooseFiles(false);
                panel.setAllowsMultipleSelection(false);
                let message = self.ivars().model.borrow().tr("Elige dónde guardar los originales", "Choose where to save the originals");
                panel.setMessage(Some(&NSString::from_str(message)));
                if panel.runModal() != 1 { return; }
                panel.URL().and_then(|url| url.path()).map(|p| PathBuf::from(p.to_string()))
            };
            self.ivars().model.borrow_mut().backup = path;
            self.render(true);
        }

        #[unsafe(method(toggleRow:))]
        fn toggle(&self, sender: &NSButton) {
            let i = sender.tag() as usize;
            let mut state = self.ivars().model.borrow_mut();
            if i >= state.rows() || state.busy { return; }
            if sender.state() == 1 { state.selected.insert(i); } else { state.selected.remove(&i); }
            drop(state);
            self.update_footer();
        }

        #[unsafe(method(pickSuggested:))]
        fn suggested(&self, _: &NSButton) {
            let mut state = self.ivars().model.borrow_mut();
            state.selected = if state.selected.is_empty() { state.recommended() } else { BTreeSet::new() };
            drop(state);
            self.render(true);
        }

        #[unsafe(method(paginate:))]
        fn paginate(&self, sender: &NSButton) {
            let mut state = self.ivars().model.borrow_mut();
            if sender.tag() == 0 { state.offset = state.offset.saturating_sub(PAGE_SIZE); }
            else if state.offset + PAGE_SIZE < state.rows() { state.offset += PAGE_SIZE; }
            drop(state);
            self.render(false);
        }

        #[unsafe(method(fileAction:))]
        fn file(&self, sender: &NSButton) {
            let state = self.ivars().model.borrow();
            let tag = sender.tag() as usize;
            let Some(row) = state.files.get(tag / 3) else { return };
            let path = row.path.clone();
            let page = state.page;
            drop(state);
            std::thread::spawn(move || {
                let result = match (page, tag % 3) {
                    (Some(List::Orphans), _) => outputs::reveal_orphan_folder(path),
                    (_, 0) => review::home().and_then(|home| outputs::listed_file(&home, &path))
                        .and_then(|real| std::process::Command::new("/usr/bin/qlmanage")
                            .arg("-p").arg(real).status().map_err(|e| e.to_string()))
                        .and_then(|status| status.success().then_some(()).ok_or("Quick Look".into())),
                    (_, 1) => outputs::open_large_file(path),
                    _ => outputs::reveal_large_file(path),
                };
                if let Err(e) = result { on_main(move |app| app.alert("Finder", &e)); }
            });
        }

        #[unsafe(method(showNotes:))]
        fn notes(&self, _: &NSButton) {
            let text = self.ivars().model.borrow().preview.as_ref()
                .map(|p| p.scan.warnings.iter().take(18).cloned().collect::<Vec<_>>().join("\n\n")).unwrap_or_default();
            self.alert("Conversation Reclaim", &text);
        }

        #[unsafe(method(confirmCleanup:))]
        fn confirm(&self, _: &NSButton) { self.confirm_cleanup(); }
    }
);

impl Delegate {
    fn setup(&self) {
        let mtm = self.mtm();
        let app = NSApplication::sharedApplication(mtm);
        let prefs = NSUserDefaults::standardUserDefaults();
        let days = prefs.integerForKey(ns_string!("days")) as u64;
        let en = prefs.boolForKey(ns_string!("english"));
        let extras = prefs.boolForKey(ns_string!("extras"));
        *self.ivars().model.borrow_mut() = Model {
            days: if DAYS.contains(&days) { days } else { 14 },
            en,
            extras,
            ..Model::default()
        };
        let menu = NSMenu::new(mtm);
        let item = NSMenuItem::new(mtm);
        let app_menu = NSMenu::new(mtm);
        // Standard responder-chain actions, routed by AppKit.
        unsafe {
            app_menu.addItemWithTitle_action_keyEquivalent(
                ns_string!("Conversation Reclaim"),
                Some(sel!(orderFrontStandardAboutPanel:)),
                ns_string!(""),
            );
            app_menu.addItemWithTitle_action_keyEquivalent(
                if en {
                    ns_string!("Hide")
                } else {
                    ns_string!("Ocultar")
                },
                Some(sel!(hide:)),
                ns_string!("h"),
            );
            app_menu.addItemWithTitle_action_keyEquivalent(
                if en {
                    ns_string!("Close")
                } else {
                    ns_string!("Cerrar")
                },
                Some(sel!(performClose:)),
                ns_string!("w"),
            );
            app_menu.addItemWithTitle_action_keyEquivalent(
                if en {
                    ns_string!("Quit")
                } else {
                    ns_string!("Salir")
                },
                Some(sel!(terminate:)),
                ns_string!("q"),
            );
        }
        item.setSubmenu(Some(&app_menu));
        menu.addItem(&item);
        app.setMainMenu(Some(&menu));
        let style = NSWindowStyleMask::Titled
            | NSWindowStyleMask::Closable
            | NSWindowStyleMask::Miniaturizable
            | NSWindowStyleMask::Resizable
            | NSWindowStyleMask::FullSizeContentView;
        // The delegate owns the window. AppKit must not release it a second time at close.
        let window = unsafe {
            let window = NSWindow::initWithContentRect_styleMask_backing_defer(
                NSWindow::alloc(mtm),
                NSRect::new(NSPoint::ZERO, NSSize::new(1000., 700.)),
                style,
                NSBackingStoreType::Buffered,
                false,
            );
            window.setReleasedWhenClosed(false);
            window.setContentMinSize(NSSize::new(865., 620.));
            window
        };
        window.setTitle(ns_string!("Conversation Reclaim Rust"));
        window.setTitleVisibility(NSWindowTitleVisibility::Hidden);
        window.setTitlebarAppearsTransparent(true);
        window.setDelegate(Some(ProtocolObject::from_ref(self)));
        window.center();
        self.ivars().window.set(window.clone()).unwrap();
        self.load(None);
        window.makeKeyAndOrderFront(None);
        #[allow(deprecated)]
        app.activateIgnoringOtherApps(true);
    }

    fn alert(&self, title: &str, body: &str) {
        let alert = NSAlert::new(self.mtm());
        alert.setMessageText(&NSString::from_str(title));
        alert.setInformativeText(&NSString::from_str(body));
        alert.runModal();
    }

    fn load(&self, page: Option<List>) {
        let mut state = self.ivars().model.borrow_mut();
        if state.busy {
            return;
        }
        state.selected.clear();
        state.preview = None;
        state.files.clear();
        state.error = None;
        state.offset = 0;
        state.page = page;
        state.busy = true;
        let days = state.days;
        let extras = state.extras;
        drop(state);
        self.render(false);
        std::thread::spawn(move || {
            let result = match page {
                None => {
                    let basic = (!extras).then(review::quick_categories);
                    Preview::load(days, basic.as_ref()).map(Loaded::Scan)
                }
                Some(list) => list.load(true, &[]).map(Loaded::Files),
            };
            on_main(move |app| {
                let mut state = app.ivars().model.borrow_mut();
                state.busy = false;
                match result {
                    Ok(Loaded::Scan(mut preview)) => {
                        preview
                            .scan
                            .categories
                            .retain(|c| c.available || c.bytes > 0);
                        preview
                            .scan
                            .categories
                            .sort_by_key(|c| std::cmp::Reverse(c.bytes));
                        state.preview = Some(Arc::new(preview));
                        state.selected = state.recommended();
                    }
                    Ok(Loaded::Files(files)) => state.files = files,
                    Err(e) => state.error = Some(e),
                }
                drop(state);
                app.render(false);
            });
        });
    }

    fn confirm_cleanup(&self) {
        let state = self.ivars().model.borrow();
        if state.selected.is_empty() || state.busy {
            return;
        }
        let preview = state.preview.clone();
        let page = state.page;
        let backup = state.backup.clone();
        let mut keys = Vec::new();
        let mut labels = Vec::new();
        for &i in &state.selected {
            if let Some(p) = &preview {
                let c = &p.scan.categories[i];
                labels.push(state.category_name(c).to_string());
                keys.push(c.key.clone());
            } else {
                labels.push(state.files[i].name.clone());
                keys.push(state.files[i].path.clone());
            }
        }
        let summary = if page.is_some() {
            state.tr("Se moverá la selección a la Papelera. Si seleccionaste carpetas, se incluirá todo su contenido.",
                "Move the selection to Trash, including everything in any selected folders.")
        } else if backup.is_some() {
            state.tr(
                "Se copiarán los originales antes de borrar archivos o recortar conversaciones.",
                "Originals will be copied before deleting files or trimming conversations.",
            )
        } else {
            state.tr("Se eliminarán los archivos elegidos de forma permanente. El historial compactado o las imágenes seleccionadas se recortarán sin respaldo.",
                "Selected files will be deleted permanently. Selected compacted history or embedded images will be trimmed without a backup.")
        };
        let alert = NSAlert::new(self.mtm());
        let verb = if page.is_some() {
            state.tr("Mover a la Papelera", "Move to Trash")
        } else {
            state.tr("Limpiar", "Clean up")
        };
        alert.setMessageText(&NSString::from_str(&format!(
            "{verb} · {}",
            human(state.selected_size())
        )));
        let mut body = format!(
            "{summary}\n\n{}",
            labels
                .iter()
                .take(10)
                .cloned()
                .collect::<Vec<_>>()
                .join("\n")
        );
        if labels.len() > 10 {
            body.push_str(&format!("\n… +{}", labels.len() - 10));
        }
        if let (None, Some(path)) = (page, &backup) {
            body.push_str(&format!("\n\n{}", path.display()));
        }
        alert.setInformativeText(&NSString::from_str(&body));
        alert.addButtonWithTitle(&NSString::from_str(state.tr("Cancelar", "Cancel")));
        alert
            .addButtonWithTitle(&NSString::from_str(verb))
            .setHasDestructiveAction(true);
        let en = state.en;
        drop(state);
        if alert.runModal() != 1001 {
            return;
        }
        self.ivars().writing.set(true);
        self.ivars().model.borrow_mut().busy = true;
        self.render(false);
        std::thread::spawn(move || {
            let result = match page {
                None => preview.unwrap().apply(keys, backup, false).map(|out| {
                    let r = out.result;
                    let skipped = r.skipped + out.omitted;
                    let mut msg = if en {
                        format!(
                            "{} processed · {skipped} skipped · {}",
                            r.applied,
                            human(r.freed_bytes)
                        )
                    } else {
                        format!(
                            "{} procesados · {skipped} omitidos · {}",
                            r.applied,
                            human(r.freed_bytes)
                        )
                    };
                    if let Some(path) = out.backup {
                        msg.push_str(&format!("\n\n{}", path.display()));
                    }
                    if skipped > 0 {
                        msg.push_str(&format!(
                            "\n\n{}",
                            r.warnings
                                .into_iter()
                                .rev()
                                .take(3)
                                .collect::<Vec<_>>()
                                .join("\n")
                        ));
                    }
                    (msg, r.manifest_path)
                }),
                Some(list) => list.trash(keys).map(|r| {
                    let label = if en {
                        "Moved to Trash"
                    } else {
                        "En la Papelera"
                    };
                    (
                        format!(
                            "{label} · {} · {}\n{}",
                            r.moved,
                            human(r.freed_bytes),
                            r.errors.join("\n")
                        ),
                        r.manifest_path,
                    )
                }),
            };
            on_main(move |app| {
                app.ivars().writing.set(false);
                app.ivars().model.borrow_mut().busy = false;
                match result {
                    Err(e) => app.alert("Conversation Reclaim", &e),
                    Ok((msg, path)) => {
                        let alert = NSAlert::new(app.mtm());
                        alert.setMessageText(if en {
                            ns_string!("Cleanup report")
                        } else {
                            ns_string!("Resultado de la limpieza")
                        });
                        alert.setInformativeText(&NSString::from_str(&msg));
                        alert.addButtonWithTitle(ns_string!("OK"));
                        alert.addButtonWithTitle(if en {
                            ns_string!("Show log")
                        } else {
                            ns_string!("Ver registro")
                        });
                        if alert.runModal() == 1001 {
                            if let Err(e) = crate::engine::reveal_manifest(&path) {
                                app.alert("Finder", &e);
                            }
                        }
                    }
                }
                app.load(page);
            });
        });
    }
}

pub fn run() {
    let mtm = MainThreadMarker::new().expect("AppKit requires the main thread");
    let app = NSApplication::sharedApplication(mtm);
    let delegate = Delegate::alloc(mtm).set_ivars(Controller::default());
    // SAFETY: this is NSObject's designated initializer.
    let delegate: Retained<Delegate> = unsafe { msg_send![super(delegate), init] };
    app.setActivationPolicy(NSApplicationActivationPolicy::Regular);
    app.setDelegate(Some(ProtocolObject::from_ref(&*delegate)));
    CONTROLLER.with(|slot| {
        let _ = slot.set(delegate);
    });
    app.run();
}
