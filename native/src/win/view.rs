use super::*;
use paint::{scaled, Area, Face::*, Layer, RAIL};

const GUTTER: i32 = 28;
const LEFT: i32 = RAIL + GUTTER;
const ROW: i32 = 66;
const TILE: i32 = 208;
const FOLDER: &str = "\u{e838}";
const IMAGE: &str = "\u{e91b}";
const NEXT_ICON: &str = "\u{e76c}";

fn switch(layer: &mut Layer, t: Theme, x: i32, y: i32, on: bool, enabled: bool) {
    let edge = if !enabled {
        t.track
    } else if on {
        t.accent
    } else {
        t.muted
    };
    layer.rect([x, y, 40, 20], 10, if on { edge } else { t.main }, edge);
    layer.solid(
        [x + if on { 24 } else { 4 }, y + 4, 12, 12],
        6,
        if on { t.on_accent } else { edge },
    );
}

fn category_style(key: &str, dark: bool) -> (&'static str, u32, u32) {
    let (icon, color, bg, bright, deep) = match key {
        "codex" => ("\u{e943}", 0x00796a, 0xe0f4ef, 0x6ae0c7, 0x1c453e),
        "claude" => ("\u{e706}", 0xc34b24, 0xffede5, 0xff9c77, 0x54362e),
        "antigravity" => ("\u{e753}", 0x2660c9, 0xe6efff, 0x87b6ff, 0x293d5f),
        "opencode" => ("\u{e756}", 0x7753bd, 0xf1eafa, 0xc0a4ff, 0x45365c),
        "images" | "media" => (IMAGE, 0xb54478, 0xfbe9f2, 0xea96bd, 0x533448),
        "codexWork" => (FOLDER, 0x9a6100, 0xffefc7, 0xf6ce72, 0x584521),
        "oldVersions" => ("\u{e81c}", 0x465dbb, 0xe6ebfc, 0x9fafff, 0x303858),
        _ => ("\u{e770}", 0x38657b, 0xe4eff4, 0x8dc8e8, 0x2c424f),
    };
    if dark {
        (icon, bright, deep)
    } else {
        (icon, color, bg)
    }
}

impl Scene {
    fn action(&mut self, t: Theme, area: Area, id: usize, title: &str, glyph: &str, enabled: bool) {
        let primary = id == REVIEW;
        let disabled = !enabled || self.busy;
        let fill = if disabled {
            t.main
        } else if primary {
            t.accent
        } else {
            t.card
        };
        let fg = if disabled {
            t.muted
        } else if primary {
            t.on_accent
        } else {
            t.ink
        };
        let hover = if primary {
            if t.dark {
                0x8ed6ff
            } else {
                0x005aa6
            }
        } else {
            t.hover
        };
        let [_, _, w, h] = area;
        let b = self.control(area, id, title, enabled, t.main);
        b.rect(
            [0, 0, w, h],
            6,
            fill,
            if primary && !disabled { fill } else { t.edge },
        );
        b.hot(fill, hover);
        if !glyph.is_empty() {
            b.glyph([9, 0, 23, h], glyph, SmallIcon, fg);
        }
        let pad = if glyph.is_empty() { 0 } else { 24 };
        b.aligned(
            [pad, 0, w - pad, h],
            title,
            if primary { Strong } else { Text },
            fg,
            DT_CENTER,
        );
    }

    fn mini(
        &mut self,
        t: Theme,
        area: Area,
        id: usize,
        caption: &str,
        glyph: &str,
        enabled: bool,
        base: u32,
    ) {
        let b = self.control(area, id, caption, enabled, base);
        b.hot(base, t.active);
        b.glyph(
            [0, 0, area[2], area[3]],
            glyph,
            SmallIcon,
            if enabled { t.ink } else { t.track },
        );
    }

    fn choose_file(&mut self, t: Theme, area: Area, id: usize, name: &str, checked: bool) {
        let b = self.control(area, id, name, true, t.card);
        b.hot(t.card, t.hover);
        let y = (area[3] - 18) / 2;
        if checked {
            b.solid([1, y, 18, 18], 4, t.accent);
            b.glyph([1, y, 18, 18], "\u{e73e}", SmallIcon, t.on_accent);
        } else {
            b.rect([1, y, 18, 18], 4, t.main, t.muted);
        }
        b.text([29, 0, area[2] - 30, area[3]], name, Strong, t.ink);
    }
}

impl Window {
    pub(super) fn choose_age(&self) -> Option<u64> {
        unsafe {
            let menu = CreatePopupMenu();
            if menu.is_null() {
                return None;
            }
            for (idx, day) in DAYS.iter().enumerate() {
                let unit = match (self.model.en, *day) {
                    (true, 1) => "day",
                    (true, _) => "days",
                    (false, 1) => "día",
                    _ => "días",
                };
                AppendMenuW(
                    menu,
                    if self.model.days == *day {
                        MF_CHECKED
                    } else {
                        MF_STRING
                    },
                    idx + 1,
                    wide(&format!("{day} {unit}")).as_ptr(),
                );
            }
            let mut r = RECT::default();
            GetWindowRect(GetDlgItem(self.hwnd, AGE as i32), &mut r);
            let choice = TrackPopupMenu(
                menu,
                TPM_RETURNCMD | TPM_NONOTIFY,
                r.left,
                r.bottom,
                0,
                self.hwnd,
                null(),
            );
            DestroyMenu(menu);
            DAYS.get(choice.wrapping_sub(1) as usize).copied()
        }
    }

    fn navigation(&self, scene: &mut Scene, h: i32) {
        let m = &self.model;
        let t = self.theme;
        scene.base.solid([0, 0, RAIL, h], 0, t.rail);
        scene.base.solid([RAIL - 1, 0, 1, h], 0, t.edge);
        scene.base.app_icon([20, 23, 32, 32]);
        scene
            .base
            .text([62, 19, 172, 40], "Conversation Reclaim", Strong, t.ink);
        scene.base.text(
            [22, 83, 192, 23],
            m.tr("Almacenamiento", "Storage"),
            Caption,
            t.muted,
        );
        for (i, (icon, label)) in [
            ("\u{ea99}", m.tr("Limpieza", "Cleanup")),
            (FOLDER, m.tr("Archivos grandes", "Large files")),
            (IMAGE, m.tr("Imágenes", "Images")),
            ("\u{e8bd}", m.tr("Chats eliminados", "Deleted chats")),
        ]
        .into_iter()
        .enumerate()
        {
            let active = m.page == PAGES[i];
            let b = scene.control(
                [12, 113 + 44 * i as i32, RAIL - 24, 40],
                FIRST_PAGE + i,
                label,
                true,
                t.rail,
            );
            if active {
                b.solid([0, 0, RAIL - 24, 40], 6, t.active);
                b.solid([0, 11, 3, 18], 2, t.accent);
            } else {
                b.hot(t.rail, t.active);
            }
            b.glyph(
                [10, 0, 26, 40],
                icon,
                Icon,
                if active { t.accent } else { t.ink },
            );
            b.text(
                [46, 0, 160, 40],
                label,
                if active { Strong } else { Text },
                t.ink,
            );
        }
        if m.page.is_none() {
            scene.base.text(
                [22, h - 258, 180, 28],
                m.tr("Opciones de limpieza", "Cleanup options"),
                Caption,
                t.muted,
            );
            let deep = m.tr("Análisis profundo", "Deep scan");
            let b = scene.control([14, h - 224, RAIL - 28, 40], DEEP, deep, true, t.rail);
            b.hot(t.rail, t.active);
            b.text([9, 0, 147, 40], deep, Text, t.ink);
            switch(b, t, 159, 10, m.extras, !m.busy);
            let days = match (m.en, m.days) {
                (true, 1) => "1 day".into(),
                (false, 1) => "1 día".into(),
                (true, n) => format!("{n} days"),
                (false, n) => format!("{n} días"),
            };
            let age = m.tr("Antigüedad", "Minimum age");
            let b = scene.control(
                [14, h - 180, RAIL - 28, 36],
                AGE,
                &format!("{age} · {days}"),
                m.extras,
                t.rail,
            );
            let fg = if m.extras { t.ink } else { t.muted };
            b.text([9, 0, 103, 36], age, Text, fg);
            b.rect(
                [111, 2, 94, 32],
                5,
                if m.extras { t.card } else { t.rail },
                t.edge,
            );
            b.text([121, 0, 61, 36], &days, Caption, fg);
            b.glyph([178, 0, 24, 36], "\u{e70d}", SmallIcon, fg);
            b.hot(t.card, t.hover);
            let backup = if m.backup.is_some() {
                m.tr("Quitar respaldo", "Remove backup")
            } else {
                m.tr("Elegir respaldo", "Choose backup")
            };
            let b = scene.control([14, h - 132, RAIL - 28, 54], BACKUP, backup, true, t.rail);
            b.hot(t.rail, t.active);
            b.glyph([5, 0, 26, 54], "\u{e8de}", Icon, t.ink);
            b.text(
                [40, 0, 146, if m.backup.is_some() { 30 } else { 54 }],
                backup,
                Text,
                t.ink,
            );
            if let Some(path) = &m.backup {
                b.aligned(
                    [40, 28, 144, 19],
                    &path.display().to_string(),
                    Caption,
                    t.muted,
                    DT_PATH_ELLIPSIS,
                );
            }
            b.glyph([184, 0, 20, 54], NEXT_ICON, SmallIcon, t.muted);
        }
        scene.base.solid([19, h - 67, RAIL - 38, 1], 0, t.edge);
        let lang = m.tr("English", "Español");
        let b = scene.control([14, h - 55, RAIL - 28, 40], LANG, lang, true, t.rail);
        b.hot(t.rail, t.active);
        b.glyph([6, 0, 26, 40], "\u{e774}", Icon, t.muted);
        b.text([40, 0, 120, 40], lang, Text, t.ink);
        b.glyph([184, 0, 20, 40], "\u{e8ab}", SmallIcon, t.muted);
    }

    fn scanning(&self, scene: &mut Scene, width: i32) {
        let m = &self.model;
        let t = self.theme;
        let title = if self.writing {
            m.tr("Aplicando cambios…", "Applying changes…")
        } else {
            m.tr("Analizando archivos…", "Scanning files…")
        };
        let b = &mut scene.base;
        b.rect([LEFT, 87, width, 112], 9, t.card, t.edge);
        b.solid([LEFT + 20, 108, 44, 44], 10, t.tint);
        b.glyph([LEFT + 20, 108, 44, 44], "\u{e8fe}", BigIcon, t.accent);
        b.text([LEFT + 80, 106, width - 96, 26], title, Subhead, t.ink);
        let caption = if self.writing {
            m.tr(
                "Espera a que termine la operación.",
                "Wait for the operation to finish.",
            )
        } else {
            m.tr(
                "Puedes revisar los resultados antes de limpiar.",
                "Review the results before cleaning up.",
            )
        };
        b.text([LEFT + 80, 133, width - 96, 22], caption, Text, t.muted);
        b.solid([LEFT + 20, 173, width - 40, 5], 3, t.track);
        b.progress([LEFT + 20, 173, width - 40, 5], t.accent);
        for n in 0..4 {
            let y = 225 + n * 72;
            b.rect([LEFT, y, width, 64], 8, t.card, t.edge);
            b.solid([LEFT + 17, y + 14, 36, 36], 9, t.main);
            b.solid([LEFT + 69, y + 17, 145 + n % 3 * 36, 10], 5, t.main);
            b.solid(
                [LEFT + 69, y + 37, (width - 215).min(335) - n % 2 * 66, 8],
                4,
                t.main,
            );
        }
    }

    fn storage_header(&self, scene: &mut Scene, width: i32) {
        let m = &self.model;
        let t = self.theme;
        let scan = &m.preview.as_ref().unwrap().scan;
        let b = &mut scene.base;
        b.rect([LEFT, 83, width, 113], 9, t.card, t.edge);
        b.solid([LEFT + 20, 102, 48, 48], 12, t.tint);
        b.glyph([LEFT + 20, 102, 48, 48], "\u{e791}", BigIcon, t.accent);
        b.text(
            [LEFT + 84, 95, width - 225, 25],
            m.tr(
                "Espacio recuperable estimado",
                "Estimated reclaimable space",
            ),
            Text,
            t.muted,
        );
        b.text(
            [LEFT + 83, 117, width - 225, 40],
            &human(scan.total_reclaimable),
            Total,
            t.ink,
        );
        let bar = width - 40;
        b.solid([LEFT + 20, 169, bar, 7], 3, t.track);
        let mut used = 0;
        let mut start = 0;
        for c in scan.categories.iter().filter(|c| c.bytes > 0) {
            used += c.bytes;
            let end = (used as f64 / scan.total_reclaimable as f64 * bar as f64).round() as i32;
            let (_, color, _) = category_style(&c.key, t.dark);
            if end > start {
                b.solid(
                    [LEFT + 20 + start, 169, (end - start - 2).max(1), 7],
                    3,
                    color,
                );
            }
            start = end;
        }
        if !scan.warnings.is_empty() {
            let title = m.tr("Ver avisos", "View notes");
            let b = scene.control(
                [LEFT + width - 145, 109, 124, 36],
                NOTES,
                title,
                true,
                t.card,
            );
            b.hot(t.card, t.hover);
            b.glyph([7, 0, 26, 36], "\u{e946}", Icon, t.accent);
            b.text([40, 0, 82, 36], title, Text, t.accent);
        }
    }

    fn category(&self, scene: &mut Scene, index: usize, y: i32, width: i32) {
        let m = &self.model;
        let t = self.theme;
        let c = &m.preview.as_ref().unwrap().scan.categories[index];
        let title = m.category_name(c);
        let selected = m.selected.contains(&index);
        let detail = if m.en {
            &c.description_en
        } else {
            &c.description_es
        };
        let status = if selected {
            m.tr("Activado", "On")
        } else {
            m.tr("Desactivado", "Off")
        };
        let id = FIRST_ROW + (index - m.offset) * ROW_BUTTONS;
        let b = scene.control(
            [LEFT, y, width, 63],
            id,
            &format!("{title}, {}, {status}", human(c.bytes)),
            c.bytes > 0,
            t.main,
        );
        b.rect([0, 0, width, 63], 8, t.card, t.edge);
        b.hot(t.card, t.hover);
        let (icon, color, bg) = category_style(&c.key, t.dark);
        b.solid([17, 13, 37, 37], 9, bg);
        b.glyph([17, 13, 37, 37], icon, Icon, color);
        b.text([69, 9, width - 244, 22], title, Strong, t.ink);
        b.text([69, 31, width - 244, 21], detail, Caption, t.muted);
        b.aligned(
            [width - 170, 0, 91, 63],
            &human(c.bytes),
            Strong,
            if c.bytes > 0 { t.ink } else { t.muted },
            DT_RIGHT,
        );
        switch(b, t, width - 58, 21, selected, c.bytes > 0);
    }

    fn image_tile(&mut self, scene: &mut Scene, area: Area, id: usize, index: usize, bg: u32) {
        let t = self.theme;
        let item = &self.model.files[index];
        let [_, _, w, h] = area;
        let side = scaled(w.max(h) - 8, self.dpi);
        if let Some(bitmap) = thumbnail(&item.path, side) {
            let b = scene.control(area, id, &item.name, true, bg);
            b.hot(bg, t.hover);
            b.bitmap([4, 4, w - 8, h - 8], bitmap);
            self.bitmaps.push(bitmap);
        } else if id == VIEWER_IMAGE {
            scene.base.aligned(
                area,
                self.model
                    .tr("Vista previa no disponible", "Preview unavailable"),
                Text,
                t.muted,
                DT_CENTER,
            );
        } else if self.model.page == Some(List::Generated) {
            scene.mini(
                t,
                area,
                id + 2,
                self.model.tr("Abrir", "Open"),
                "\u{e8e5}",
                true,
                bg,
            );
        }
    }

    fn file_row(&mut self, scene: &mut Scene, index: usize, y: i32, width: i32) {
        let t = self.theme;
        let id = FIRST_ROW + (index - self.model.offset) * ROW_BUTTONS;
        scene.base.rect([LEFT, y, width, 63], 8, t.card, t.edge);
        let photo = self.model.page != Some(List::Orphans) && self.model.files[index].is_image();
        if photo {
            self.image_tile(scene, [LEFT + 8, y + 4, 55, 55], id + 1, index, t.card);
        }
        let m = &self.model;
        let file = &m.files[index];
        let left = if photo { 70 } else { 16 };
        scene.choose_file(
            t,
            [LEFT + left, y + 6, width - left - 190, 26],
            id,
            &file.name,
            m.selected.contains(&index),
        );
        let mut info = file.info.clone();
        if file.git {
            info = format!("Git · {info}");
        }
        if file.orphan && m.page == Some(List::Outputs) {
            info = format!("{} · {info}", m.tr("Chat eliminado", "Deleted chat"));
        }
        if file.copy.is_some() {
            info = format!("{} · {info}", m.tr("Con copia", "Copy found"));
        }
        if let Some(newer) = &file.newer {
            info = format!("→ {newer} · {info}");
        }
        scene.base.text(
            [LEFT + left + 29, y + 32, width - left - 215, 22],
            &info,
            Caption,
            t.muted,
        );
        scene.base.aligned(
            [LEFT + width - 185, y, 85, 63],
            &human(file.bytes),
            Strong,
            t.ink,
            DT_RIGHT,
        );
        if m.page != Some(List::Orphans) {
            scene.mini(
                t,
                [LEFT + width - 84, y + 14, 34, 34],
                id + 3,
                m.tr("Abrir", "Open"),
                "\u{e8a7}",
                true,
                t.card,
            );
        }
        scene.mini(
            t,
            [LEFT + width - 46, y + 14, 34, 34],
            id + 2,
            m.tr("Mostrar en carpeta", "Show in folder"),
            FOLDER,
            true,
            t.card,
        );
    }

    fn photo_card(&mut self, scene: &mut Scene, index: usize, x: i32, y: i32, width: i32) {
        let t = self.theme;
        let id = FIRST_ROW + (index - self.model.offset) * ROW_BUTTONS;
        scene.base.rect([x, y, width, TILE - 10], 8, t.card, t.edge);
        self.image_tile(
            scene,
            [x + 6, y + 6, width - 12, 128],
            id + 1,
            index,
            t.card,
        );
        let m = &self.model;
        let file = &m.files[index];
        scene.choose_file(
            t,
            [x + 12, y + 136, width - 24, 28],
            id,
            &file.name,
            m.selected.contains(&index),
        );
        let mut detail = human(file.bytes);
        if file.copy.is_some() {
            detail.push_str(m.tr(" · Con copia", " · Copy found"));
        }
        scene
            .base
            .text([x + 12, y + 164, width - 54, 24], &detail, Caption, t.muted);
        scene.mini(
            t,
            [x + width - 39, y + 160, 29, 29],
            id + 2,
            m.tr("Mostrar en carpeta", "Show in folder"),
            FOLDER,
            true,
            t.card,
        );
    }

    fn viewer_panel(&mut self, scene: &mut Scene, index: usize, width: i32, h: i32) {
        let t = self.theme;
        scene
            .base
            .rect([LEFT, 84, width, h - 175], 8, t.card, t.edge);
        self.image_tile(
            scene,
            [LEFT + 5, 90, width - 10, h - 187],
            VIEWER_IMAGE,
            index,
            t.card,
        );
        let m = &self.model;
        let file = &m.files[index];
        let y = h - 67;
        scene.mini(
            t,
            [LEFT, y, 35, 35],
            BACK,
            m.tr("Anterior", "Previous"),
            "\u{e76b}",
            m.files[..index].iter().any(|f| f.is_image()),
            t.main,
        );
        scene.mini(
            t,
            [LEFT + 40, y, 35, 35],
            NEXT,
            m.tr("Siguiente", "Next"),
            NEXT_ICON,
            m.files[index + 1..].iter().any(|f| f.is_image()),
            t.main,
        );
        scene.base.text(
            [LEFT + 91, y, width - 325, 35],
            &format!("{} · {}", file.name, human(file.bytes)),
            Text,
            t.ink,
        );
        let id = FIRST_ROW + (index - m.offset) * ROW_BUTTONS + 3;
        scene.action(
            t,
            [LEFT + width - 215, y, 100, 35],
            id,
            m.tr("Abrir", "Open"),
            "\u{e8a7}",
            true,
        );
        scene.action(
            t,
            [LEFT + width - 102, y, 102, 35],
            DISMISS,
            m.tr("Cerrar", "Close"),
            "",
            true,
        );
    }

    fn footer(&self, scene: &mut Scene, width: i32, h: i32) {
        let m = &self.model;
        let t = self.theme;
        let count = m.selected.len();
        scene
            .base
            .solid([RAIL, h - 78, width + 2 * GUTTER, 1], 0, t.edge);
        let label = if m.en {
            format!("{count} selected")
        } else if m.page.is_none() {
            if count == 1 {
                "1 categoría seleccionada".to_owned()
            } else {
                format!("{count} categorías seleccionadas")
            }
        } else if count == 1 {
            "1 elemento seleccionado".to_owned()
        } else {
            format!("{count} elementos seleccionados")
        };
        scene
            .base
            .text([LEFT, h - 63, width - 377, 21], &label, Caption, t.muted);
        scene.base.text(
            [LEFT, h - 43, width - 377, 28],
            &human(m.selected_size()),
            Subhead,
            t.ink,
        );
        if count > 0 || m.page.is_none() {
            let title = if count > 0 {
                m.tr("Desmarcar todo", "Deselect all")
            } else {
                m.tr("Recomendados", "Suggested")
            };
            let enabled = count > 0 || !m.recommended().is_empty();
            scene.action(
                t,
                [LEFT + width - 358, h - 57, 157, 37],
                SUGGESTED,
                title,
                "",
                enabled,
            );
        }
        let (title, icon) = if m.page.is_none() {
            (m.tr("Revisar limpieza", "Review cleanup"), "\u{ea99}")
        } else {
            (m.tr("Mover a Papelera", "Recycle"), "\u{e74d}")
        };
        scene.action(
            t,
            [LEFT + width - 189, h - 57, 189, 37],
            REVIEW,
            title,
            icon,
            count > 0,
        );
    }

    fn list(&mut self, scene: &mut Scene, width: i32, h: i32) {
        let t = self.theme;
        let cleanup = self.model.page.is_none();
        let grid = self.model.page == Some(List::Generated);
        let top = if cleanup {
            self.storage_header(scene, width);
            240
        } else {
            126
        };
        let columns = ((width + 10) / 182).max(2) as usize;
        self.capacity = if grid {
            columns * ((h - top - 88) / TILE).max(1) as usize
        } else {
            ((h - top - 84) / ROW).max(1) as usize
        };
        let count = self.model.rows();
        self.model.offset = (self.model.offset / self.capacity) * self.capacity;
        let start = self.model.offset;
        let end = (start + self.capacity).min(count);
        let m = &self.model;
        let heading = if cleanup {
            m.tr("Categorías", "Categories").to_owned()
        } else {
            let total = m.files.iter().map(|f| f.bytes).sum();
            format!(
                "{count} {}  ·  {}",
                m.tr("elementos", "items"),
                human(total)
            )
        };
        scene.base.text(
            [LEFT, top - 42, width - 195, 35],
            &heading,
            if cleanup { Subhead } else { Text },
            if cleanup { t.ink } else { t.muted },
        );
        if count > self.capacity {
            let right = LEFT + width;
            scene.base.aligned(
                [right - 218, top - 42, 130, 35],
                &format!("{}–{end} {} {count}", start + 1, m.tr("de", "of")),
                Caption,
                t.muted,
                DT_RIGHT,
            );
            scene.mini(
                t,
                [right - 76, top - 42, 34, 34],
                BACK,
                m.tr("Anterior", "Previous"),
                "\u{e76b}",
                start > 0,
                t.main,
            );
            scene.mini(
                t,
                [right - 34, top - 42, 34, 34],
                NEXT,
                m.tr("Siguiente", "Next"),
                NEXT_ICON,
                end < count,
                t.main,
            );
        }
        for index in start..end {
            let pos = (index - start) as i32;
            if grid {
                let cell = (width + 10) / columns as i32;
                self.photo_card(
                    scene,
                    index,
                    LEFT + pos % columns as i32 * cell,
                    top + pos / columns as i32 * TILE,
                    cell - 10,
                );
            } else if cleanup {
                self.category(scene, index, top + pos * ROW, width);
            } else {
                self.file_row(scene, index, top + pos * ROW, width);
            }
        }
        self.footer(scene, width, h);
    }

    pub(super) fn render(&mut self) {
        let mut rect = RECT::default();
        let focus = unsafe {
            GetClientRect(self.hwnd, &mut rect);
            GetDlgCtrlID(GetFocus())
        };
        if rect.right == 0 || rect.bottom == 0 {
            return;
        }
        let w = rect.right * 96 / self.dpi;
        let h = rect.bottom * 96 / self.dpi;
        let width = w - LEFT - GUTTER;
        self.clear();
        let t = self.theme;
        t.titlebar(self.hwnd);
        let mut scene = Scene::new(self.dpi);
        let m = &self.model;
        scene.busy = m.busy;
        scene.base.solid([0, 0, w + 2, h + 2], 0, t.main);
        self.navigation(&mut scene, h);
        let title = match m.page {
            None => m.tr("Limpieza", "Cleanup"),
            Some(List::Outputs) => m.tr("Archivos grandes", "Large files"),
            Some(List::Generated) => m.tr("Imágenes generadas", "Generated images"),
            Some(List::Orphans) => m.tr("Chats eliminados", "Deleted chats"),
        };
        scene
            .base
            .text([LEFT, 18, width - 192, 49], title, Title, t.ink);
        scene.action(
            t,
            [LEFT + width - 179, 25, 179, 36],
            SCAN,
            m.tr("Analizar de nuevo", "Scan again"),
            "\u{e72c}",
            true,
        );
        if m.busy {
            self.scanning(&mut scene, width);
        } else if let Some(i) = self.viewer {
            self.viewer_panel(&mut scene, i, width, h);
        } else if m.rows() == 0 {
            let msg = m
                .error
                .as_deref()
                .unwrap_or_else(|| m.tr("No hay elementos para mostrar", "No items to show"));
            scene.base.glyph(
                [LEFT, h / 2 - 61, width, 46],
                if m.error.is_some() {
                    "\u{e7ba}"
                } else {
                    "\u{e73e}"
                },
                BigIcon,
                t.accent,
            );
            scene.base.aligned(
                [LEFT, h / 2 - 12, width, 36],
                msg,
                Subhead,
                t.ink,
                DT_CENTER,
            );
        } else {
            self.list(&mut scene, width, h);
        }
        scene.present(self, focus);
    }
}
