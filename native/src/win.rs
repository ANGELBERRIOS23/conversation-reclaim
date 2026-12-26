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
    System::{Com::*, LibraryLoader::GetModuleHandleW, SystemServices::*},
    UI::{Controls::*, Input::KeyboardAndMouse::EnableWindow, Shell::*, WindowsAndMessaging::*},
};

const ACTION: u32 = WM_APP + 1;
const READY: u32 = WM_APP + 2;
const RESIZE: u32 = WM_APP + 3;
const CLOSE: u32 = WM_APP + 4;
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
            size.ptMinTrackSize = POINT { x: 870, y: 640 };
        }
        WM_CTLCOLORSTATIC | WM_CTLCOLORBTN => {
            SetBkColor(w as HDC, GetSysColor(COLOR_WINDOW));
            SetTextColor(w as HDC, GetSysColor(COLOR_WINDOWTEXT));
            return GetSysColorBrush(COLOR_WINDOW) as isize;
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
    fonts: [HFONT; 4],
    summary: HWND,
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
                let i = DAYS
                    .iter()
                    .position(|day| *day == self.model.days)
                    .unwrap_or(2);
                self.model.days = DAYS[(i + 1) % DAYS.len()];
                return self.load(None);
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
                        self.update_total();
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

    fn control(&mut self, area: [i32; 4], id: usize, title: &str, style: u32, font: usize) -> HWND {
        let class = if id == 0 { "STATIC" } else { "BUTTON" };
        let [x, y, w, h] = area;
        let flags = WS_CHILD | WS_VISIBLE | style | if id == 0 { 0 } else { WS_TABSTOP };
        unsafe {
            let child = CreateWindowExW(
                0,
                wide(class).as_ptr(),
                wide(title).as_ptr(),
                flags,
                x,
                y,
                w,
                h,
                self.hwnd,
                id as HMENU,
                GetModuleHandleW(null()),
                null(),
            );
            if !child.is_null() {
                SendMessageW(child, WM_SETFONT, self.fonts[font] as usize, 1);
                self.controls.push(child);
            }
            child
        }
    }

    fn label(&mut self, area: [i32; 4], text: &str, font: usize) -> HWND {
        self.control(
            area,
            0,
            text,
            SS_CENTERIMAGE | SS_ENDELLIPSIS | SS_NOPREFIX,
            font,
        )
    }

    fn button(&mut self, area: [i32; 4], id: usize, text: &str, enabled: bool) -> HWND {
        self.control(area, id, text, if enabled { 0 } else { WS_DISABLED }, 0)
    }

    fn check(&mut self, area: [i32; 4], id: usize, text: &str, checked: bool, enabled: bool) {
        let flags = BS_AUTOCHECKBOX as u32 | if enabled { 0 } else { WS_DISABLED };
        let child = self.control(area, id, &text.replace('&', "&&"), flags, 0);
        unsafe {
            SendMessageW(child, BM_SETCHECK, checked as usize, 0);
        }
    }

    fn image(&mut self, area: [i32; 4], id: usize, index: usize) {
        let path = &self.model.files[index].path;
        let max = area[2].min(area[3]) - 8;
        let bitmap = thumbnail(path, max);
        if let Some(bitmap) = bitmap {
            let child = self.control(area, id, "", (BS_BITMAP | BS_FLAT) as u32, 0);
            unsafe {
                SendMessageW(child, BM_SETIMAGE, IMAGE_BITMAP as usize, bitmap as isize);
            }
            self.bitmaps.push(bitmap);
        } else {
            if id == VIEWER_IMAGE {
                self.label(
                    area,
                    self.model
                        .tr("Vista previa no disponible", "Preview unavailable"),
                    0,
                );
            } else if self.model.page == Some(List::Generated) {
                self.button(area, id + 2, self.model.tr("Abrir", "Open"), true);
            }
        }
    }

    fn update_total(&self) {
        let count = self.model.selected.len();
        let text = format!(
            "{} · {} {}",
            human(self.model.selected_size()),
            count,
            self.model.tr("en selección", "selected")
        );
        unsafe {
            SetWindowTextW(self.summary, wide(&text).as_ptr());
            EnableWindow(GetDlgItem(self.hwnd, REVIEW as i32), (count != 0) as i32);
            let clear = GetDlgItem(self.hwnd, SUGGESTED as i32);
            SetWindowTextW(
                clear,
                wide(if count == 0 {
                    self.model.tr("Recomendados", "Suggested")
                } else {
                    self.model.tr("Desmarcar", "Deselect all")
                })
                .as_ptr(),
            );
            EnableWindow(
                clear,
                (count != 0 || !self.model.recommended().is_empty()) as i32,
            );
        }
    }

    fn render(&mut self) {
        let mut rect = RECT::default();
        unsafe {
            GetClientRect(self.hwnd, &mut rect);
        }
        let (w, h) = (rect.right, rect.bottom);
        if w < 1 || h < 1 {
            return;
        }
        self.clear();
        let (page, busy, en) = (self.model.page, self.model.busy, self.model.en);
        let tr = |es: &'static str, english: &'static str| if en { english } else { es };
        let x = 232;
        let width = w - x - 26;
        self.label([21, 22, 197, 26], "Conversation", 1);
        self.label([21, 47, 190, 26], "Reclaim Rust", 1);
        let tabs = [
            tr("Limpieza", "Cleanup"),
            tr("Archivos grandes", "Large files"),
            tr("Imágenes", "Images"),
            tr("Chats eliminados", "Deleted chats"),
        ];
        for (i, name) in tabs.iter().enumerate() {
            let active = page == PAGES[i];
            let b = self.button(
                [18, 104 + i as i32 * 46, 187, 39],
                FIRST_PAGE + i,
                name,
                !busy,
            );
            if active {
                unsafe {
                    SendMessageW(b, WM_SETFONT, self.fonts[1] as usize, 1);
                }
            }
        }
        if page.is_none() {
            self.check(
                [22, h - 214, 187, 26],
                DEEP,
                tr("Análisis profundo", "Deep scan"),
                self.model.extras,
                !busy,
            );
            self.button(
                [18, h - 179, 187, 32],
                AGE,
                &format!(
                    "{} · {} {}",
                    tr("Antigüedad", "Age"),
                    self.model.days,
                    tr("días", "days")
                ),
                !busy && self.model.extras,
            );
            self.button(
                [18, h - 131, 187, 34],
                BACKUP,
                if self.model.backup.is_some() {
                    tr("Quitar respaldo", "Remove backup")
                } else {
                    tr("Elegir respaldo…", "Choose backup…")
                },
                !busy,
            );
            if let Some(path) = self.model.backup.clone() {
                self.label([20, h - 95, 187, 24], &path.display().to_string(), 3);
            }
        }
        self.button([18, h - 54, 187, 33], LANG, tr("English", "Español"), !busy);
        let title = tabs[PAGES.iter().position(|p| *p == page).unwrap_or(0)];
        self.label([x, 20, width - 176, 39], title, 2);
        self.button(
            [w - 188, 21, 162, 36],
            SCAN,
            tr("Analizar de nuevo", "Scan again"),
            !busy,
        );
        if busy {
            self.label(
                [x, 118, width, 48],
                if self.writing {
                    tr("Aplicando cambios…", "Applying changes…")
                } else {
                    tr("Analizando archivos…", "Scanning files…")
                },
                1,
            );
            return;
        }
        let count = self.model.rows();
        if count == 0 {
            let message = self
                .model
                .error
                .clone()
                .unwrap_or_else(|| tr("Sin elementos", "No items").into());
            self.label([x, 100, width, 60], &message, 1);
            return;
        }
        if let Some(i) = self.viewer {
            let item = &self.model.files[i];
            let title = format!("{} · {}", item.name, human(item.bytes));
            self.label([x, 69, width, 28], &title, 1);
            self.image([x, 106, width, h - 189], VIEWER_IMAGE, i);
            self.button(
                [x, h - 61, 101, 35],
                BACK,
                tr("Anterior", "Previous"),
                self.model.files[..i].iter().any(|f| f.is_image()),
            );
            self.button(
                [x + 107, h - 61, 101, 35],
                NEXT,
                tr("Siguiente", "Next"),
                self.model.files[i + 1..].iter().any(|f| f.is_image()),
            );
            self.button(
                [x + 222, h - 61, 107, 35],
                FIRST_ROW + (i - self.model.offset) * ROW_BUTTONS + 3,
                tr("Abrir", "Open"),
                true,
            );
            self.button(
                [w - 146, h - 61, 120, 35],
                DISMISS,
                tr("Cerrar", "Close"),
                true,
            );
            return;
        }
        let grid = page == Some(List::Generated);
        let columns = (width / 180).max(2) as usize;
        self.capacity = if grid {
            columns * ((h - 205) / 196).max(1) as usize
        } else {
            ((h - 205) / 62).max(1) as usize
        };
        let start = self.model.offset;
        let end = (start + self.capacity).min(count);
        let summary = if let Some(preview) = &self.model.preview {
            format!(
                "{} · {}",
                tr(
                    "Espacio recuperable estimado",
                    "Estimated reclaimable space"
                ),
                human(preview.scan.total_reclaimable)
            )
        } else {
            format!(
                "{count} {} · {}",
                tr("elementos", "items"),
                human(self.model.files.iter().map(|r| r.bytes).sum())
            )
        };
        self.label([x, 72, width - 157, 28], &summary, 1);
        if self
            .model
            .preview
            .as_ref()
            .is_some_and(|p| !p.scan.warnings.is_empty())
        {
            self.button(
                [w - 158, 72, 132, 29],
                NOTES,
                tr("Ver avisos", "Notes"),
                true,
            );
        }
        for i in start..end {
            let n = i - start;
            let id = FIRST_ROW + n * ROW_BUTTONS;
            let checked = self.model.selected.contains(&i);
            if grid {
                let cell = width / columns as i32;
                let left = x + (n % columns) as i32 * cell;
                let top = 111 + (n / columns) as i32 * 196;
                self.image([left, top, cell - 10, 130], id + 1, i);
                let file = &self.model.files[i];
                let detail = if file.copy.is_some() {
                    format!("{} · {}", human(file.bytes), tr("Con copia", "Copy found"))
                } else {
                    human(file.bytes)
                };
                let name = file.name.clone();
                self.check([left, top + 133, cell - 10, 23], id, &name, checked, true);
                self.label([left, top + 156, cell - 63, 23], &detail, 3);
                self.button(
                    [left + cell - 62, top + 155, 52, 24],
                    id + 2,
                    tr("Ruta", "Show"),
                    true,
                );
                continue;
            }
            let y = 110 + n as i32 * 62;
            let size = human(self.model.size(i));
            if let Some(preview) = &self.model.preview {
                let category = &preview.scan.categories[i];
                let title = self.model.category_name(category).to_string();
                let detail = if en {
                    category.description_en.clone()
                } else {
                    category.description_es.clone()
                };
                let active = category.bytes > 0;
                self.check([x, y, width - 122, 26], id, &title, checked, active);
                self.label([x + 20, y + 26, width - 26, 24], &detail, 3);
                self.label([w - 133, y, 107, 26], &size, 1);
            } else {
                let file = &self.model.files[i];
                let name = file.name.clone();
                let photo = page != Some(List::Orphans) && file.is_image();
                let mut info = file.info.clone();
                if file.git {
                    info = format!("Git · {info}");
                }
                if file.copy.is_some() {
                    info = format!("{} · {info}", tr("Con copia", "Copy found"));
                }
                if let Some(newer) = &file.newer {
                    info = format!("→ {newer} · {info}");
                }
                let left = if photo {
                    self.image([x, y, 51, 51], id + 1, i);
                    x + 59
                } else {
                    x
                };
                self.check([left, y, w - 296 - left, 27], id, &name, checked, true);
                self.label([left + 18, y + 26, w - 302 - left, 24], &info, 3);
                self.label([w - 290, y + 8, 93, 30], &size, 0);
                if page != Some(List::Orphans) {
                    self.button([w - 194, y + 8, 72, 32], id + 3, tr("Abrir", "Open"), true);
                }
                self.button(
                    [w - 116, y + 8, 90, 32],
                    id + 2,
                    tr("Carpeta", "Folder"),
                    true,
                );
            }
        }
        if count > self.capacity || start > 0 {
            self.button([x, h - 97, 41, 27], BACK, "‹", start > 0);
            self.label(
                [x + 54, h - 96, 154, 26],
                &format!("{}–{end} / {count}", start + 1),
                0,
            );
            self.button([x + 211, h - 97, 41, 27], NEXT, "›", end < count);
        }
        self.summary = self.label([x, h - 59, width - 349, 38], "", 1);
        self.button([w - 363, h - 59, 144, 37], SUGGESTED, "", true);
        self.button(
            [w - 206, h - 59, 180, 37],
            REVIEW,
            if page.is_some() {
                tr("Mover a Papelera…", "Recycle…")
            } else {
                tr("Revisar limpieza…", "Review cleanup…")
            },
            true,
        );
        self.update_total();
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

fn font(height: i32, weight: i32) -> HFONT {
    unsafe {
        CreateFontW(
            -height,
            0,
            0,
            0,
            weight,
            0,
            0,
            0,
            DEFAULT_CHARSET as u32,
            0,
            0,
            CLEARTYPE_QUALITY as u32,
            0,
            wide("Segoe UI").as_ptr(),
        )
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
        let class = wide("ReclaimRustWindow");
        let instance = GetModuleHandleW(null());
        let wc = WNDCLASSW {
            lpfnWndProc: Some(window_proc),
            hInstance: instance,
            lpszClassName: class.as_ptr(),
            hIcon: LoadIconW(instance, 1usize as _),
            hCursor: LoadCursorW(null_mut(), IDC_ARROW),
            hbrBackground: GetSysColorBrush(COLOR_WINDOW),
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
            1040,
            760,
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
            fonts: [font(15, 400), font(17, 600), font(27, 600), font(13, 400)],
            summary: null_mut(),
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
                RESIZE if msg.hwnd == hwnd => window.render(),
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
        for font in window.fonts {
            DeleteObject(font);
        }
        CoUninitialize();
    }
    std::process::ExitCode::SUCCESS
}
