//! Win32 runs the controls and the message loop on one thread. Workers send
//! owned Rust results through a channel; posted window messages only wake us.
use crate::{
    desktop::{Loaded, Model, DAYS, PAGES},
    human, outputs,
    review::{self, List},
};
use std::{
    mem::size_of,
    path::PathBuf,
    ptr::{null, null_mut},
    sync::mpsc,
    thread,
};
use windows::core::PCWSTR;
use windows::Win32::UI::Shell::{
    IShellItemImageFactory, SHCreateItemFromParsingName, SIIGBF_THUMBNAILONLY,
};
use windows_sys::Win32::{
    Foundation::*,
    Graphics::Gdi::*,
    System::{Com::*, LibraryLoader::GetModuleHandleW},
    UI::{
        Controls::*,
        HiDpi::*,
        Input::KeyboardAndMouse::{GetFocus, SetFocus},
        Shell::*,
        WindowsAndMessaging::*,
    },
};

mod paint;
mod view;
use paint::{Scene, Theme};

const ACTION: u32 = WM_APP + 1;
const READY: u32 = WM_APP + 2;
const RESIZE: u32 = WM_APP + 3;
const CLOSE: u32 = WM_APP + 4;
const SCROLL: u32 = WM_APP + 5;
const FIRST_PAGE: usize = 10;
const SCAN: usize = 20;
const DEEP: usize = 21;
const AGE: usize = 22;
const BACKUP: usize = 23;
const LANG: usize = 24;
const SUGGESTED: usize = 25;
const REVIEW: usize = 26;
const BACK: usize = 27;
const NEXT: usize = 28;
const NOTES: usize = 29;
const DISMISS: usize = 30;
const VIEWER_IMAGE: usize = 31;
const FIRST_ROW: usize = 100;
const ROW_BUTTONS: usize = 4;
const NAME: &str = "Conversation Reclaim Rust";

fn wide(text: &str) -> Vec<u16> {
    text.encode_utf16().chain([0]).collect()
}

unsafe extern "system" fn window_proc(hwnd: HWND, msg: u32, w: WPARAM, l: LPARAM) -> LRESULT {
    match msg {
        WM_ERASEBKGND => return 1,
        WM_PAINT => paint::window(hwnd, None),
        WM_PRINTCLIENT => paint::window(hwnd, Some(w as HDC)),
        WM_DRAWITEM if l != 0 => {
            paint::button(&*(l as *const DRAWITEMSTRUCT));
            return 1;
        }
        WM_SETTINGCHANGE | WM_THEMECHANGED => {
            PostMessageW(hwnd, RESIZE, 0, 0);
        }
        WM_MOUSEWHEEL => {
            PostMessageW(hwnd, SCROLL, w, 0);
        }
        WM_TIMER if w == 1 => paint::animate(hwnd),
        WM_COMMAND if w >> 16 == BN_CLICKED as usize && l != 0 => {
            PostMessageW(hwnd, ACTION, w & 0xffff, l);
        }
        WM_CLOSE => {
            PostMessageW(hwnd, CLOSE, 0, 0);
        }
        WM_SIZE if w != SIZE_MINIMIZED as usize => {
            PostMessageW(hwnd, RESIZE, 0, 0);
        }
        WM_GETMINMAXINFO => {
            let size = &mut *(l as *mut MINMAXINFO);
            let dpi = GetDpiForWindow(hwnd).max(96) as i32;
            size.ptMinTrackSize = POINT {
                x: 870 * dpi / 96,
                y: 622 * dpi / 96,
            };
        }
        WM_DESTROY => PostQuitMessage(0),
        _ => return DefWindowProcW(hwnd, msg, w, l),
    }
    0
}

enum Reply {
    List(Result<Loaded, String>),
    Cleanup(Result<String, String>),
}

struct Window {
    hwnd: HWND,
    model: Model,
    controls: Vec<HWND>,
    bitmaps: Vec<HBITMAP>,
    dpi: i32,
    theme: Theme,
    capacity: usize,
    viewer: Option<usize>,
    writing: bool,
    sender: mpsc::Sender<Reply>,
}

impl Window {
    fn worker(&self, job: impl FnOnce() -> Reply + Send + 'static) {
        let sender = self.sender.clone();
        let hwnd = self.hwnd as usize;
        thread::spawn(move || {
            if sender.send(job()).is_ok() {
                unsafe {
                    PostMessageW(hwnd as HWND, READY, 0, 0);
                }
            }
        });
    }

    fn load(&mut self, page: Option<List>) {
        self.viewer = None;
        let model = &mut self.model;
        model.page = page;
        model.selected.clear();
        model.offset = 0;
        model.preview = None;
        model.files.clear();
        model.error = None;
        model.busy = true;
        let (days, extras) = (model.days, model.extras);
        self.render();
        self.worker(move || Reply::List(Loaded::read(page, days, extras)));
    }

    fn receive(&mut self, reply: Reply) {
        match reply {
            Reply::List(result) => {
                self.model.finish(result);
                self.render();
            }
            Reply::Cleanup(result) => {
                self.writing = false;
                match result {
                    Ok(message) => {
                        self.dialog(&message, MB_ICONINFORMATION);
                    }
                    Err(error) => {
                        self.dialog(&error, MB_ICONERROR);
                    }
                }
                self.load(self.model.page);
            }
        }
    }

    fn dialog(&self, message: &str, flags: u32) -> i32 {
        unsafe {
            MessageBoxW(
                self.hwnd,
                wide(message).as_ptr(),
                wide(NAME).as_ptr(),
                flags,
            )
        }
    }

    fn choose_backup(&self) -> Option<PathBuf> {
        let title = wide(
            self.model
                .tr("Guardar los originales en", "Save originals in"),
        );
        let info = BROWSEINFOW {
            hwndOwner: self.hwnd,
            lpszTitle: title.as_ptr(),
            ulFlags: BIF_RETURNONLYFSDIRS | BIF_NEWDIALOGSTYLE | BIF_EDITBOX,
            ..Default::default()
        };
        unsafe {
            let folder = SHBrowseForFolderW(&info);
            if folder.is_null() {
                return None;
            }
            let mut path = [0u16; 260];
            let ok = SHGetPathFromIDListW(folder, path.as_mut_ptr());
            CoTaskMemFree(folder.cast());
            if ok == 0 {
                return None;
            }
            let len = path.iter().position(|c| *c == 0)?;
            Some(PathBuf::from(String::from_utf16(&path[..len]).ok()?))
        }
    }

    fn confirm(&mut self) {
        let m = &self.model;
        if m.selected.is_empty() {
            return;
        }
        let mut keys = vec![];
        let mut names = vec![];
        for &i in &m.selected {
            if let Some(preview) = &m.preview {
                let c = &preview.scan.categories[i];
                keys.push(c.key.clone());
                names.push(m.category_name(c).to_owned());
            } else {
                keys.push(m.files[i].path.clone());
                names.push(m.files[i].name.clone());
            }
        }
        let warning = if m.page.is_some() {
            m.tr(
                "¿Mover la selección y el contenido de las carpetas a la Papelera?",
                "Move selected items, including folder contents, to the Recycle Bin?",
            )
        } else {
            m.tr("¿Eliminar los datos seleccionados permanentemente? Las conversaciones seleccionadas pueden recortarse.",
                "Permanently remove selected data? Selected conversations may be trimmed.")
        };
        let mut details = format!(
            "{warning}\n\n{} · {}\n{}",
            keys.len(),
            human(m.selected_size()),
            names
                .iter()
                .take(10)
                .cloned()
                .collect::<Vec<_>>()
                .join("\n")
        );
        if names.len() > 10 {
            details.push_str(&format!("\n… +{}", names.len() - 10));
        }
        if m.page.is_none() {
            let backup = m
                .backup
                .as_ref()
                .map(|p| p.display().to_string())
                .unwrap_or_else(|| m.tr("Sin respaldo", "No backup").into());
            details.push_str(&format!("\n\n{backup}"));
        }
        if self.dialog(&details, MB_ICONWARNING | MB_YESNO | MB_DEFBUTTON2) != IDYES {
            return;
        }
        let (preview, page, backup, en) = (m.preview.clone(), m.page, m.backup.clone(), m.en);
        self.writing = true;
        self.model.busy = true;
        self.render();
        self.worker(move || {
            let result = if let Some(list) = page {
                list.trash(keys).map(|r| {
                    format!(
                        "{} · {} · {}\n{}\n{}",
                        if en {
                            "Moved to Recycle Bin"
                        } else {
                            "En la Papelera"
                        },
                        r.moved,
                        human(r.freed_bytes),
                        r.manifest_path,
                        r.errors.join("\n")
                    )
                })
            } else if let Some(plan) = preview {
                plan.apply(keys, backup, false).map(|out| {
                    let r = out.result;
                    let mut msg = format!(
                        "{} · {} {} · {} {}\n{}",
                        human(r.freed_bytes),
                        r.applied,
                        if en { "processed" } else { "procesados" },
                        r.skipped + out.omitted,
                        if en { "skipped" } else { "omitidos" },
                        r.manifest_path
                    );
                    if let Some(path) = out.backup {
                        msg.push_str(&format!("\n{}", path.display()));
                    }
                    msg
                })
            } else {
                Err("Missing preview".into())
            };
            Reply::Cleanup(result)
        });
    }

    fn action(&mut self, id: usize) {
        if self.model.busy {
            return;
        }
        let page = self.model.page;
        if (FIRST_PAGE..FIRST_PAGE + PAGES.len()).contains(&id) {
            self.load(PAGES[id - FIRST_PAGE]);
            return;
        }
        match id {
            SCAN => return self.load(page),
            DEEP => {
                self.model.extras = !self.model.extras;
                return self.load(None);
            }
            AGE => {
                if let Some(days) = self.choose_age() {
                    self.model.days = days;
                    self.load(None);
                }
                return;
            }
            LANG => self.model.en = !self.model.en,
            BACKUP => {
                self.model.backup = if self.model.backup.is_some() {
                    None
                } else {
                    self.choose_backup()
                };
            }
            NOTES => {
                if let Some(p) = &self.model.preview {
                    self.dialog(
                        &p.scan
                            .warnings
                            .iter()
                            .take(12)
                            .cloned()
                            .collect::<Vec<_>>()
                            .join("\n\n"),
                        MB_ICONINFORMATION,
                    );
                }
                return;
            }
            REVIEW => return self.confirm(),
            SUGGESTED => {
                if self.model.selected.is_empty() {
                    self.model.selected = self.model.recommended();
                } else {
                    self.model.selected.clear();
                }
            }
            DISMISS | VIEWER_IMAGE => self.viewer = None,
            BACK | NEXT => {
                if let Some(index) = self.viewer {
                    let files = &self.model.files;
                    let next = if id == BACK {
                        (0..index).rev().find(|&i| files[i].is_image())
                    } else {
                        (index + 1..files.len()).find(|&i| files[i].is_image())
                    };
                    if let Some(i) = next {
                        self.viewer = Some(i);
                        self.model.offset = i / self.capacity * self.capacity;
                    }
                } else if id == BACK {
                    self.model.offset = self.model.offset.saturating_sub(self.capacity);
                } else if self.model.offset + self.capacity < self.model.rows() {
                    self.model.offset += self.capacity;
                }
            }
            _ if id >= FIRST_ROW => {
                let index = self.model.offset + (id - FIRST_ROW) / ROW_BUTTONS;
                if index >= self.model.rows() {
                    return;
                }
                match (id - FIRST_ROW) % ROW_BUTTONS {
                    0 => {
                        if !self.model.selected.insert(index) {
                            self.model.selected.remove(&index);
                        }
                        self.render();
                        return;
                    }
                    kind if page.is_some() => {
                        let item = &self.model.files[index];
                        if kind == 1 && item.is_image() && page != Some(List::Orphans) {
                            self.viewer = Some(index);
                        } else {
                            let path = item.path.clone();
                            let result = if page == Some(List::Orphans) {
                                outputs::reveal_orphan_folder(path)
                            } else if kind == 2 {
                                outputs::reveal_large_file(path)
                            } else {
                                outputs::open_large_file(path)
                            };
                            if let Err(err) = result {
                                self.dialog(&err, MB_ICONERROR);
                            }
                            return;
                        }
                    }
                    _ => return,
                }
            }
            _ => return,
        }
        self.render();
    }

    fn clear(&mut self) {
        // Bitmap buttons do not own their HBITMAP. Destroy the buttons first.
        unsafe {
            for child in self.controls.drain(..) {
                DestroyWindow(child);
            }
            for image in self.bitmaps.drain(..) {
                DeleteObject(image);
            }
        }
    }
}

fn thumbnail(path: &str, side: i32) -> Option<HBITMAP> {
    let home = review::home().ok()?;
    outputs::listed_file(&home, path).ok()?;
    let name = wide(path);
    // Shell decodes at the requested size and uses installed system codecs.
    unsafe {
        let factory: IShellItemImageFactory =
            SHCreateItemFromParsingName(PCWSTR(name.as_ptr()), None).ok()?;
        let size = windows::Win32::Foundation::SIZE { cx: side, cy: side };
        factory
            .GetImage(size, SIIGBF_THUMBNAILONLY)
            .ok()
            .map(|bmp| bmp.0)
    }
}

pub fn run() -> std::process::ExitCode {
    // A single STA owns all HWNDs, GDI objects and shell interfaces.
    unsafe {
        if CoInitializeEx(null(), COINIT_APARTMENTTHREADED as u32) < 0 {
            return std::process::ExitCode::FAILURE;
        }
        InitCommonControlsEx(&INITCOMMONCONTROLSEX {
            dwSize: size_of::<INITCOMMONCONTROLSEX>() as u32,
            dwICC: ICC_STANDARD_CLASSES,
        });
        SetProcessDpiAwarenessContext(DPI_AWARENESS_CONTEXT_SYSTEM_AWARE);
        let dpi = GetDpiForSystem().max(96) as i32;
        let class = wide("ReclaimRustWindow");
        let instance = GetModuleHandleW(null());
        let wc = WNDCLASSW {
            lpfnWndProc: Some(window_proc),
            hInstance: instance,
            lpszClassName: class.as_ptr(),
            hIcon: LoadIconW(instance, 1usize as _),
            hCursor: LoadCursorW(null_mut(), IDC_ARROW),

            ..Default::default()
        };
        if RegisterClassW(&wc) == 0 {
            return std::process::ExitCode::FAILURE;
        }
        let hwnd = CreateWindowExW(
            0,
            class.as_ptr(),
            wide(NAME).as_ptr(),
            WS_OVERLAPPEDWINDOW | WS_CLIPCHILDREN,
            CW_USEDEFAULT,
            CW_USEDEFAULT,
            (1090 * dpi / 96).min(GetSystemMetrics(SM_CXSCREEN)),
            (828 * dpi / 96).min(GetSystemMetrics(SM_CYSCREEN) - 48 * dpi / 96),
            null_mut(),
            null_mut(),
            instance,
            null(),
        );
        if hwnd.is_null() {
            return std::process::ExitCode::FAILURE;
        }
        let (sender, receiver) = mpsc::channel();
        let mut window = Window {
            hwnd,
            model: Model {
                days: 14,
                ..Model::default()
            },
            controls: vec![],
            bitmaps: vec![],
            dpi,
            theme: Theme::current(),
            capacity: 1,
            viewer: None,
            writing: false,
            sender,
        };
        ShowWindow(hwnd, SW_SHOW);
        window.load(None);
        let mut msg = MSG::default();
        while GetMessageW(&mut msg, null_mut(), 0, 0) > 0 {
            match msg.message {
                READY if msg.hwnd == hwnd => {
                    if let Ok(reply) = receiver.try_recv() {
                        window.receive(reply);
                    }
                }
                SCROLL if msg.hwnd == hwnd && !window.model.busy && window.viewer.is_none() => {
                    if window.model.rows() > window.capacity {
                        let delta = (msg.wParam >> 16) as i16;
                        window.action(if delta > 0 { BACK } else { NEXT });
                    }
                }
                RESIZE if msg.hwnd == hwnd => {
                    window.theme = Theme::current();
                    window.render();
                }
                ACTION if msg.hwnd == hwnd => {
                    if GetDlgItem(hwnd, msg.wParam as i32) == msg.lParam as HWND {
                        window.action(msg.wParam);
                    }
                }
                CLOSE if msg.hwnd == hwnd => {
                    if !window.writing {
                        window.clear();
                        DestroyWindow(hwnd);
                    }
                }
                WM_KEYDOWN if window.viewer.is_some() && matches!(msg.wParam, 27 | 37 | 39) => {
                    window.action(match msg.wParam {
                        37 => BACK,
                        39 => NEXT,
                        _ => DISMISS,
                    });
                }
                _ => {
                    if IsDialogMessageW(hwnd, &msg) == 0 {
                        TranslateMessage(&msg);
                        DispatchMessageW(&msg);
                    }
                }
            }
        }
        paint::reset();
        CoUninitialize();
    }
    std::process::ExitCode::SUCCESS
}
