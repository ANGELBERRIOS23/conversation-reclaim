use super::*;
use objc2::runtime::Sel;

const SIDEBAR: f64 = 216.;
const MARGIN: f64 = 30.;
const ROW: f64 = 67.;

// Use top-based coordinates in the layout, leaving AppKit's coordinate system intact.
fn frame(view: &NSView, [x, y, width, height]: [f64; 4]) -> NSRect {
    NSRect::new(
        NSPoint::new(x, view.bounds().size.height - y - height),
        NSSize::new(width, height),
    )
}

fn add(parent: &NSView, child: &NSView) {
    // We create separate views and keep their entire hierarchy on the main thread.
    parent.addSubview(child);
}

fn background(parent: &NSView, area: [f64; 4], radius: f64, color: &NSColor) {
    let block = NSBox::initWithFrame(NSBox::alloc(parent.mtm()), frame(parent, area));
    block.setBoxType(NSBoxType::Custom);
    block.setTitlePosition(NSTitlePosition::NoTitle);
    block.setBorderWidth(0.);
    block.setCornerRadius(radius);
    block.setFillColor(color);
    add(parent, &block);
}

fn label(
    parent: &NSView,
    area: [f64; 4],
    text: &str,
    size: f64,
    weight: f64,
    color: &NSColor,
) -> Retained<NSTextField> {
    let text = NSString::from_str(text);
    let field = NSTextField::labelWithString(&text, parent.mtm());
    field.setFrame(frame(parent, area));
    field.setFont(Some(&NSFont::systemFontOfSize_weight(size, weight)));
    field.setMaximumNumberOfLines(1);
    field.setLineBreakMode(NSLineBreakMode::ByTruncatingTail);
    field.setTextColor(Some(color));
    field.setToolTip(Some(&text));
    add(parent, &field);
    field
}

fn icon(parent: &NSView, area: [f64; 4], name: &str, color: &NSColor) {
    if let Some(image) =
        NSImage::imageWithSystemSymbolName_accessibilityDescription(&NSString::from_str(name), None)
    {
        let view = NSImageView::imageViewWithImage(&image, parent.mtm());
        view.setFrame(frame(parent, area));
        view.setContentTintColor(Some(color));
        view.setImageScaling(NSImageScaling::ScaleProportionallyUpOrDown);
        add(parent, &view);
    }
}

fn symbol(key: &str) -> (&'static str, Retained<NSColor>) {
    match key {
        "claude" => ("sun.max.fill", NSColor::systemOrangeColor()),
        "codex" => ("terminal.fill", NSColor::systemBlueColor()),
        "images" => ("photo.on.rectangle.angled", NSColor::systemPurpleColor()),
        "codexWork" => ("folder.fill", NSColor::systemTealColor()),
        "oldVersions" => ("clock.arrow.circlepath", NSColor::systemIndigoColor()),
        "media" => ("paperclip", NSColor::systemPinkColor()),
        "antigravity" => ("sparkles", NSColor::systemBlueColor()),
        "opencode" => ("cube.fill", NSColor::systemTealColor()),
        _ => (
            "chevron.left.forwardslash.chevron.right",
            NSColor::systemIndigoColor(),
        ),
    }
}

impl Delegate {
    pub(super) fn button(
        &self,
        parent: &NSView,
        area: [f64; 4],
        title: &str,
        selector: Sel,
        tag: usize,
    ) -> Retained<NSButton> {
        // Selectors supplied below are the Delegate handlers taking one NSButton.
        let button = unsafe {
            NSButton::buttonWithTitle_target_action(
                &NSString::from_str(title),
                Some(self),
                Some(selector),
                self.mtm(),
            )
        };
        button.setTag(tag as isize);
        button.setFrame(frame(parent, area));
        add(parent, &button);
        button
    }

    fn sidebar(&self, root: &NSView, state: &Model) {
        let height = root.bounds().size.height;
        let side = NSVisualEffectView::initWithFrame(
            NSVisualEffectView::alloc(self.mtm()),
            frame(root, [0., 0., SIDEBAR, height]),
        );
        side.setMaterial(NSVisualEffectMaterial::Sidebar);
        side.setState(NSVisualEffectState::Active);
        side.setAutoresizingMask(NSAutoresizingMaskOptions::ViewHeightSizable);
        add(root, &side);
        let secondary = NSColor::secondaryLabelColor();
        let ink = NSColor::labelColor();
        let blue = NSColor::systemBlueColor();
        if let Some(image) = NSApplication::sharedApplication(self.mtm()).applicationIconImage() {
            let badge = NSImageView::imageViewWithImage(&image, self.mtm());
            badge.setFrame(frame(&side, [15., 45., 46., 46.]));
            add(&side, &badge);
        }
        label(
            &side,
            [68., 50., 142., 20.],
            "Conversation",
            15.,
            0.32,
            &ink,
        );
        label(&side, [68., 68., 140., 21.], "Reclaim", 15., 0.32, &ink);
        label(
            &side,
            [20., 120., 170., 16.],
            state.tr("Almacenamiento", "Storage"),
            11.,
            0.28,
            &secondary,
        );
        label(
            &side,
            [20., 205., 170., 16.],
            "Codex",
            11.,
            0.28,
            &secondary,
        );
        let nav = [
            (145., "internaldrive", state.tr("Limpieza", "Cleanup")),
            (230., "folder", state.tr("Archivos grandes", "Large files")),
            (272., "photo.on.rectangle", state.tr("Imágenes", "Images")),
            (
                314.,
                "bubble.left.and.bubble.right",
                state.tr("Chats eliminados", "Deleted chats"),
            ),
        ];
        for (i, (y, sf, name)) in nav.iter().enumerate() {
            let active = state.page == PAGES[i];
            if active {
                background(
                    &side,
                    [12., *y, 192., 36.],
                    10.,
                    &blue.colorWithAlphaComponent(0.14),
                );
            }
            icon(&side, [23., y + 8., 21., 20.], sf, &blue);
            let b = self.button(&side, [50., *y, 151., 36.], name, sel!(choosePage:), i);
            b.setBordered(false);
            b.setAlignment(NSTextAlignment::Left);
            b.setFont(Some(&NSFont::systemFontOfSize_weight(
                13.,
                if active { 0.30 } else { 0. },
            )));
            b.setEnabled(!state.busy);
        }

        if state.page.is_none() {
            let extras = unsafe {
                NSButton::checkboxWithTitle_target_action(
                    &NSString::from_str(state.tr("Análisis profundo", "Deep scan")),
                    Some(self),
                    Some(sel!(includeExtras:)),
                    self.mtm(),
                )
            };
            extras.setFrame(frame(&side, [18., height - 241., 188., 27.]));
            extras.setState(state.extras as isize);
            extras.setEnabled(!state.busy);
            extras.setToolTip(Some(&NSString::from_str(state.tr(
                "Incluye imágenes en chats, borradores de Codex y versiones anteriores",
                "Include chat images, Codex drafts and old versions",
            ))));
            add(&side, &extras);
            label(
                &side,
                [20., height - 200., 180., 19.],
                state.tr("Antigüedad mínima", "Minimum age"),
                12.,
                0.22,
                &secondary,
            );
            let dropdown = NSPopUpButton::initWithFrame_pullsDown(
                NSPopUpButton::alloc(self.mtm()),
                frame(&side, [17., height - 179., 182., 30.]),
                false,
            );
            for (index, days) in DAYS.iter().enumerate() {
                let unit = match (*days, state.en) {
                    (1, true) => "day",
                    (1, false) => "día",
                    (_, true) => "days",
                    _ => "días",
                };
                dropdown.addItemWithTitle(&NSString::from_str(&format!("{days} {unit}")));
                if *days == state.days {
                    dropdown.selectItemAtIndex(index as isize);
                }
            }
            unsafe {
                dropdown.setTarget(Some(self));
                dropdown.setAction(Some(sel!(changeDays:)));
            }
            dropdown.setToolTip(Some(&NSString::from_str(state.tr(
                "Se aplica a imágenes de chats, archivos de trabajo y respaldos antiguos",
                "Applies to chat images, work files and old backups",
            ))));
            dropdown.setEnabled(!state.busy && state.extras);
            add(&side, &dropdown);
            label(
                &side,
                [20., height - 130., 180., 18.],
                state.tr("Respaldo", "Backup"),
                12.,
                0.22,
                &secondary,
            );
            let backup = state.backup.as_ref().map(|p| p.display().to_string());
            let button = self.button(
                &side,
                [16., height - 109., 184., 30.],
                if backup.is_some() {
                    state.tr("Quitar respaldo", "Remove backup")
                } else {
                    state.tr("Elegir carpeta…", "Choose folder…")
                },
                sel!(pickBackup:),
                0,
            );
            button.setEnabled(!state.busy);
            if let Some(path) = backup {
                label(
                    &side,
                    [21., height - 77., 171., 16.],
                    &path,
                    10.,
                    0.,
                    &secondary,
                )
                .setLineBreakMode(NSLineBreakMode::ByTruncatingHead);
            }
        }
        background(
            &side,
            [20., height - 54., 176., 1.],
            0.,
            &NSColor::separatorColor(),
        );
        icon(&side, [21., height - 39., 17., 17.], "globe", &secondary);
        let lang = self.button(
            &side,
            [42., height - 44., 104., 26.],
            state.tr("English", "Español"),
            sel!(language:),
            0,
        );
        lang.setBordered(false);
        lang.setAlignment(NSTextAlignment::Left);
        lang.setEnabled(!self.ivars().writing.get());
        background(
            root,
            [SIDEBAR, 0., 1., height],
            0.,
            &NSColor::separatorColor(),
        );
    }

    pub(super) fn render(&self, preserve_scroll: bool) {
        let Some(window) = self.ivars().window.get() else {
            return;
        };
        let state = self.ivars().model.borrow();
        self.ivars()
            .generation
            .fetch_add(1, std::sync::atomic::Ordering::Relaxed);
        self.ivars().thumbnails.borrow_mut().clear();
        let old = self.ivars().scroll.take();
        let from_top = if preserve_scroll {
            old.as_ref()
                .and_then(|scroll| {
                    scroll.documentView().map(|v| {
                        v.bounds().size.height
                            - scroll.documentVisibleRect().origin.y
                            - scroll.documentVisibleRect().size.height
                    })
                })
                .unwrap_or_default()
        } else {
            0.
        };
        self.ivars().footer.take();
        let bounds = window.contentView().unwrap().bounds();
        let root = NSView::initWithFrame(NSView::alloc(self.mtm()), bounds);
        let height = bounds.size.height;
        let x = SIDEBAR + MARGIN;
        let width = bounds.size.width - x - MARGIN;
        let ink = NSColor::labelColor();
        let muted = NSColor::secondaryLabelColor();
        background(
            &root,
            [SIDEBAR, 0., bounds.size.width - SIDEBAR, height],
            0.,
            &NSColor::windowBackgroundColor(),
        );
        self.sidebar(&root, &state);
        let title = match state.page {
            None => state.tr("Limpieza", "Cleanup"),
            Some(List::Outputs) => state.tr("Archivos grandes", "Large files"),
            Some(List::Generated) => state.tr("Imágenes generadas", "Generated images"),
            Some(List::Orphans) => state.tr("Chats eliminados", "Deleted chats"),
        };
        label(&root, [x, 34., width - 190., 36.], title, 25., 0.36, &ink);
        let refresh = self.button(
            &root,
            [x + width - 137., 34., 140., 32.],
            state.tr("Analizar de nuevo", "Scan again"),
            sel!(refresh:),
            0,
        );
        refresh.setEnabled(!state.busy);
        let count = state.rows();
        if state.busy || state.error.is_some() || count == 0 {
            let msg = if let Some(error) = &state.error {
                error
            } else if self.ivars().writing.get() {
                state.tr("Aplicando cambios…", "Applying changes…")
            } else if state.busy {
                state.tr("Analizando archivos…", "Scanning files…")
            } else {
                state.tr("Sin elementos para mostrar", "No items found")
            };
            if state.busy {
                let spinner = NSProgressIndicator::initWithFrame(
                    NSProgressIndicator::alloc(self.mtm()),
                    frame(&root, [x + width / 2. - 16., height / 2. - 45., 32., 32.]),
                );
                spinner.setStyle(NSProgressIndicatorStyle::Spinning);
                spinner.setIndeterminate(true);
                unsafe {
                    spinner.startAnimation(None);
                }
                add(&root, &spinner);
            } else {
                icon(
                    &root,
                    [x + width / 2. - 18., height / 2. - 50., 36., 36.],
                    "checkmark.circle",
                    &muted,
                );
            }
            label(&root, [x, height / 2., width, 25.], msg, 15., 0.18, &muted)
                .setAlignment(NSTextAlignment::Center);
            window.setContentView(Some(&root));
            return;
        }

        let end = (state.offset + PAGE_SIZE).min(count);
        let top = if let Some(preview) = &state.preview {
            let scan = &preview.scan;
            let recommended: u64 = scan
                .categories
                .iter()
                .filter(|c| c.recommended)
                .map(|c| c.bytes)
                .sum();
            let other = scan.total_reclaimable - recommended;
            let blue = NSColor::systemBlueColor();
            let violet = NSColor::systemPurpleColor();
            background(
                &root,
                [x, 87., width, 146.],
                16.,
                &NSColor::labelColor().colorWithAlphaComponent(0.045),
            );
            label(
                &root,
                [x + 22., 103., width - 100., 19.],
                state.tr(
                    "Espacio recuperable estimado",
                    "Estimated reclaimable space",
                ),
                13.,
                0.16,
                &muted,
            );
            label(
                &root,
                [x + 21., 122., width - 70., 45.],
                &human(scan.total_reclaimable),
                34.,
                0.38,
                &ink,
            );
            icon(
                &root,
                [x + width - 66., 109., 39., 39.],
                "internaldrive.fill",
                &blue,
            );
            let total_width = width - 44.;
            let blue_width =
                total_width * (recommended as f64 / scan.total_reclaimable.max(1) as f64);
            background(
                &root,
                [x + 22., 174., total_width, 10.],
                5.,
                &NSColor::separatorColor(),
            );
            if blue_width > 1. {
                background(&root, [x + 22., 174., blue_width, 10.], 4., &blue);
            }
            if other > 0 && total_width - blue_width > 3. {
                background(
                    &root,
                    [
                        x + 24. + blue_width,
                        174.,
                        total_width - blue_width - 2.,
                        10.,
                    ],
                    4.,
                    &violet,
                );
            }
            for (dx, color, key, size) in [
                (
                    22.,
                    blue,
                    state.tr("Recomendado", "Recommended"),
                    recommended,
                ),
                (248., violet, state.tr("Opcional", "Optional"), other),
            ] {
                background(&root, [x + dx, 202., 9., 9.], 4.5, &color);
                label(
                    &root,
                    [x + dx + 16., 198., 211., 20.],
                    &format!("{key}  ·  {}", human(size)),
                    12.,
                    0.1,
                    &muted,
                );
            }
            label(
                &root,
                [x, 258., width - 220., 24.],
                state.tr("Categorías", "Categories"),
                17.,
                0.29,
                &ink,
            );
            if !scan.warnings.is_empty() {
                let notes = self.button(
                    &root,
                    [x + width - 150., 253., 150., 30.],
                    state.tr("Ver avisos", "View notes"),
                    sel!(showNotes:),
                    0,
                );
                notes.setBordered(false);
                notes.setAlignment(NSTextAlignment::Right);
                notes.setContentTintColor(Some(&NSColor::systemBlueColor()));
            }
            292.
        } else {
            let total: u64 = state.files.iter().map(|r| r.bytes).sum();
            label(
                &root,
                [x, 83., width - 190., 24.],
                &format!(
                    "{count} {}  ·  {}",
                    if count == 1 {
                        state.tr("elemento", "item")
                    } else {
                        state.tr("elementos", "items")
                    },
                    human(total)
                ),
                15.,
                0.18,
                &muted,
            );
            if count > PAGE_SIZE {
                let prev = self.button(
                    &root,
                    [x + width - 166., 78., 37., 30.],
                    "‹",
                    sel!(paginate:),
                    0,
                );
                prev.setEnabled(state.offset > 0);
                let next = self.button(
                    &root,
                    [x + width - 35., 78., 37., 30.],
                    "›",
                    sel!(paginate:),
                    1,
                );
                next.setEnabled(end < count);
                label(
                    &root,
                    [x + width - 130., 84., 95., 20.],
                    &format!("{}–{end}", state.offset + 1),
                    13.,
                    0.15,
                    &muted,
                )
                .setAlignment(NSTextAlignment::Center);
            }
            125.
        };
        let available = height - top - 88.;
        let scroll = NSScrollView::initWithFrame(
            NSScrollView::alloc(self.mtm()),
            frame(&root, [x, top, width, available]),
        );
        scroll.setDrawsBackground(false);
        scroll.setHasVerticalScroller(true);
        scroll.setAutohidesScrollers(true);
        let gallery = state.page == Some(List::Generated);
        let columns = ((width / 178.).floor() as usize).max(2);
        let content_height = if gallery {
            (end - state.offset).div_ceil(columns) as f64 * 211.
        } else {
            ROW * (end - state.offset) as f64
        };
        let list_height = content_height.max(available);
        let list = NSView::initWithFrame(
            NSView::alloc(self.mtm()),
            NSRect::new(NSPoint::ZERO, NSSize::new(width, list_height)),
        );
        if !gallery {
            background(
                &list,
                [0., 0., width, content_height],
                14.,
                &NSColor::labelColor().colorWithAlphaComponent(0.045),
            );
        }
        for i in state.offset..end {
            let n = i - state.offset;
            if gallery {
                let cell_width = (width + 12.) / columns as f64;
                self.card(
                    &list,
                    &state,
                    i,
                    (n % columns) as f64 * cell_width,
                    (n / columns) as f64 * 211.,
                    cell_width - 12.,
                );
            } else {
                self.row(&list, &state, i, n as f64 * ROW, width);
            }
        }
        self.start_thumbnails(&state);
        scroll.setDocumentView(Some(&list));
        add(&root, &scroll);
        window.setContentView(Some(&root));
        list.scrollPoint(NSPoint::new(
            0.,
            (list_height - available - from_top).max(0.),
        ));
        self.ivars().scroll.replace(Some(scroll));
        drop(state);
        self.update_footer();
    }

    fn thumbnail(&self, list: &NSView, state: &Model, i: usize, area: [f64; 4]) {
        let button = self.button(list, area, "", sel!(fileAction:), i * 3);
        button.setBordered(false);
        button.setImagePosition(NSCellImagePosition::ImageOnly);
        button.setImageScaling(NSImageScaling::ScaleProportionallyUpOrDown);
        button.setImage(
            NSImage::imageWithSystemSymbolName_accessibilityDescription(ns_string!("photo"), None)
                .as_deref(),
        );
        button.setToolTip(Some(&NSString::from_str(&format!(
            "{} · {}",
            state.tr("Ampliar", "Enlarge"),
            state.files[i].name
        ))));
        self.ivars().thumbnails.borrow_mut().push((i, button));
    }

    fn card(&self, parent: &NSView, state: &Model, i: usize, x: f64, y: f64, width: f64) {
        let file = &state.files[i];
        background(
            parent,
            [x, y, width, 199.],
            12.,
            &NSColor::labelColor().colorWithAlphaComponent(0.055),
        );
        self.thumbnail(parent, state, i, [x + 6., y + 6., width - 12., 136.]);
        let check = unsafe {
            NSButton::checkboxWithTitle_target_action(
                ns_string!(""),
                Some(self),
                Some(sel!(toggleRow:)),
                self.mtm(),
            )
        };
        check.setTag(i as isize);
        check.setState(state.selected.contains(&i) as isize);
        check.setFrame(frame(parent, [x + 9., y + 148., 23., 22.]));
        check.setToolTip(Some(&NSString::from_str(&file.name)));
        add(parent, &check);
        let title = label(
            parent,
            [x + 34., y + 151., width - 65., 20.],
            &file.name,
            12.,
            0.24,
            &NSColor::labelColor(),
        );
        title.setLineBreakMode(NSLineBreakMode::ByTruncatingMiddle);
        let reveal = self.button(
            parent,
            [x + width - 29., y + 146., 24., 25.],
            "",
            sel!(fileAction:),
            i * 3 + 2,
        );
        reveal.setBordered(false);
        reveal.setImage(
            NSImage::imageWithSystemSymbolName_accessibilityDescription(
                ns_string!("folder"),
                Some(ns_string!("Finder")),
            )
            .as_deref(),
        );
        reveal.setToolTip(Some(&NSString::from_str(&file.path)));
        let mut detail = human(file.bytes);
        if file.copy.is_some() {
            detail.push_str(state.tr("   ·   Con copia", "   ·   Copy found"));
        }
        let info = label(
            parent,
            [x + 12., y + 174., width - 23., 18.],
            &detail,
            11.,
            0.,
            &NSColor::secondaryLabelColor(),
        );
        info.setToolTip(Some(&NSString::from_str(
            file.copy.as_ref().unwrap_or(&file.info),
        )));
    }

    fn row(&self, list: &NSView, state: &Model, i: usize, y: f64, width: f64) {
        let muted = NSColor::secondaryLabelColor();
        let ink = NSColor::labelColor();
        if i > state.offset {
            background(
                list,
                [16., y, width - 32., 0.5],
                0.,
                &NSColor::separatorColor(),
            );
        }
        let check = unsafe {
            NSButton::checkboxWithTitle_target_action(
                ns_string!(""),
                Some(self),
                Some(sel!(toggleRow:)),
                self.mtm(),
            )
        };
        check.setTag(i as isize);
        check.setState(if state.selected.contains(&i) { 1 } else { 0 });
        check.setFrame(frame(list, [14., y + 22., 22., 23.]));
        check.setEnabled(state.size(i) > 0 || state.page.is_some());
        add(list, &check);
        let name;
        let detail;
        let right;
        let (sf, color) = if let Some(preview) = &state.preview {
            let c = &preview.scan.categories[i];
            name = state.category_name(c);
            detail = if state.en {
                c.description_en.clone()
            } else {
                c.description_es.clone()
            };
            right = width - 120.;
            label(
                list,
                [right, y + 36., 98., 16.],
                &format!(
                    "{} {}",
                    c.items,
                    if c.items == 1 {
                        state.tr("elemento", "item")
                    } else {
                        state.tr("elementos", "items")
                    }
                ),
                11.,
                0.,
                &muted,
            )
            .setAlignment(NSTextAlignment::Right);
            symbol(&c.key)
        } else {
            let file = &state.files[i];
            name = &file.name;
            let mut parts = Vec::new();
            if file.git {
                parts.push("Git".to_string());
            }
            if file.copy.is_some() {
                parts.push(state.tr("Copia idéntica", "Identical copy").to_string());
            }
            if file.orphan && state.page != Some(List::Orphans) {
                parts.push(state.tr("Chat eliminado", "Deleted chat").to_string());
            }
            if let Some(newer) = &file.newer {
                parts.push(format!("→ {newer}"));
            }
            parts.push(file.info.clone());
            detail = parts.join("  ·  ");
            right = width - 212.;
            for (n, (sf, text)) in [
                ("eye", state.tr("Vista rápida", "Quick Look")),
                ("arrow.up.forward.app", state.tr("Abrir", "Open")),
                ("folder", "Finder"),
            ]
            .iter()
            .enumerate()
            {
                if n < 2 && state.page == Some(List::Orphans) {
                    continue;
                }
                let b = self.button(
                    list,
                    [width - 106. + n as f64 * 29., y + 18., 29., 30.],
                    "",
                    sel!(fileAction:),
                    i * 3 + n,
                );
                b.setBordered(false);
                let title = NSString::from_str(text);
                b.setImage(
                    NSImage::imageWithSystemSymbolName_accessibilityDescription(
                        &NSString::from_str(sf),
                        Some(&title),
                    )
                    .as_deref(),
                );
                b.setToolTip(Some(&title));
                b.setContentTintColor(Some(&NSColor::systemBlueColor()));
            }
            match state.page {
                Some(List::Orphans) => ("folder.fill", NSColor::systemTealColor()),
                Some(List::Generated) => symbol("images"),
                _ => ("doc.fill", NSColor::systemBlueColor()),
            }
        };
        check.setToolTip(Some(&NSString::from_str(name)));
        if state.page == Some(List::Outputs) && state.files[i].is_image() {
            self.thumbnail(list, state, i, [37., y + 9., 49., 49.]);
        } else {
            background(
                list,
                [44., y + 16., 35., 35.],
                9.,
                &color.colorWithAlphaComponent(0.13),
            );
            icon(list, [51., y + 23., 21., 21.], sf, &color);
        }
        label(
            list,
            [92., y + 13., right - 95., 21.],
            name,
            14.,
            0.25,
            &ink,
        );
        let info = label(
            list,
            [92., y + 35., right - 95., 20.],
            &detail,
            12.,
            0.,
            &muted,
        );
        if state.page.is_some() {
            let file = &state.files[i];
            let tip = format!(
                "{}\n{}",
                file.path,
                file.copy.as_deref().unwrap_or_default()
            );
            info.setToolTip(Some(&NSString::from_str(&tip)));
        }
        let dy = if state.page.is_none() { 14. } else { 24. };
        label(
            list,
            [right, y + dy, 98., 21.],
            &human(state.size(i)),
            14.,
            0.24,
            &ink,
        )
        .setAlignment(NSTextAlignment::Right);
    }

    pub(super) fn update_footer(&self) {
        let state = self.ivars().model.borrow();
        let root = self.ivars().window.get().unwrap().contentView().unwrap();
        if let Some(view) = self.ivars().footer.take() {
            view.removeFromSuperview();
        }
        let width = root.bounds().size.width - SIDEBAR - 2. * MARGIN;
        let footer = NSView::initWithFrame(
            NSView::alloc(self.mtm()),
            NSRect::new(NSPoint::new(SIDEBAR + MARGIN, 0.), NSSize::new(width, 80.)),
        );
        let count = state.selected.len();
        let text = format!(
            "{}  ·  {count} {}",
            human(state.selected_size()),
            state.tr("en selección", "selected")
        );
        label(
            &footer,
            [0., 31., width - 330., 23.],
            &text,
            14.,
            0.26,
            &NSColor::labelColor(),
        );
        if count > 0 || state.page.is_none() {
            let title = if count == 0 {
                state.tr("Recomendados", "Recommended")
            } else {
                state.tr("Desmarcar", "Deselect all")
            };
            let clear = self.button(
                &footer,
                [width - 326., 22., 145., 36.],
                title,
                sel!(pickSuggested:),
                0,
            );
            clear.setBordered(false);
            clear.setEnabled(count > 0 || !state.recommended().is_empty());
        }
        let action = if state.page.is_some() {
            state.tr("Mover a Papelera…", "Move to Trash…")
        } else {
            state.tr("Revisar limpieza…", "Review cleanup…")
        };
        let button = self.button(
            &footer,
            [width - 179., 21., 181., 38.],
            action,
            sel!(confirmCleanup:),
            0,
        );
        button.setEnabled(count > 0);
        button.setBezelColor(Some(&NSColor::systemBlueColor()));
        button.setKeyEquivalent(ns_string!("\r"));
        add(&root, &footer);
        self.ivars().footer.replace(Some(footer));
    }
}
