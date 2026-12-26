use super::*;
use objc2::AnyThread;
use objc2_core_foundation::{CFBoolean, CFDictionary, CFNumber, CFRetained, CFType, CFURL};
use objc2_core_graphics::CGImage;
use objc2_image_io::{
    kCGImageSourceCreateThumbnailFromImageAlways, kCGImageSourceCreateThumbnailWithTransform,
    kCGImageSourceShouldCacheImmediately, kCGImageSourceThumbnailMaxPixelSize, CGImageSource,
};
use std::sync::atomic::Ordering;

// Immutable ImageIO output is transferred once. NSImage stays on the main thread.
struct Decoded(CFRetained<CGImage>);
unsafe impl Send for Decoded {}

impl Decoded {
    fn load(path: &str, pixels: i32) -> Option<Self> {
        let file = outputs::listed_file(&review::home().ok()?, path).ok()?;
        let url = CFURL::from_file_path(file)?;
        let yes = CFBoolean::new(true);
        let limit = CFNumber::new_i32(pixels);
        // The keys accept booleans except for the numeric maximum dimension.
        unsafe {
            let options = CFDictionary::<CFType, CFType>::from_slices(
                &[
                    kCGImageSourceCreateThumbnailFromImageAlways,
                    kCGImageSourceCreateThumbnailWithTransform,
                    kCGImageSourceShouldCacheImmediately,
                    kCGImageSourceThumbnailMaxPixelSize,
                ],
                &[yes, yes, yes, &limit],
            );
            let source = CGImageSource::with_url(&url, None)?;
            source
                .thumbnail_at_index(0, Some(options.as_ref()))
                .map(Self)
        }
    }

    fn image(self, _mtm: MainThreadMarker) -> Retained<NSImage> {
        let size = NSSize::new(
            CGImage::width(Some(&self.0)) as f64,
            CGImage::height(Some(&self.0)) as f64,
        );
        NSImage::initWithCGImage_size(NSImage::alloc(), &self.0, size)
    }
}

impl Delegate {
    pub(super) fn start_thumbnails(&self, state: &Model) {
        let targets: Vec<_> = self
            .ivars()
            .thumbnails
            .borrow()
            .iter()
            .map(|(i, _)| (*i, state.files[*i].path.clone()))
            .collect();
        if targets.is_empty() {
            return;
        }
        let generation = self.ivars().generation.clone();
        let current = generation.load(Ordering::Relaxed);
        std::thread::spawn(move || {
            for (i, path) in targets {
                if generation.load(Ordering::Relaxed) != current {
                    break;
                }
                if let Some(image) = Decoded::load(&path, 384) {
                    on_main(move |app| {
                        if app.ivars().generation.load(Ordering::Relaxed) != current {
                            return;
                        }
                        let targets = app.ivars().thumbnails.borrow();
                        if let Some((_, button)) = targets.iter().find(|(index, _)| *index == i) {
                            button.setImage(Some(&image.image(app.mtm())));
                        }
                    });
                }
            }
        });
    }

    pub(super) fn show_image(&self, index: usize) {
        let state = self.ivars().model.borrow();
        let Some(item) = state.files.get(index) else {
            return;
        };
        let Some(image) = Decoded::load(&item.path, 2200) else {
            let message = state.tr("No se pudo leer esta imagen.", "Unable to read this image.");
            drop(state);
            self.alert("Conversation Reclaim", message);
            return;
        };
        let mtm = self.mtm();
        let window = if let Some(existing) = self.ivars().viewer.borrow().as_ref() {
            existing.clone()
        } else {
            let style = NSWindowStyleMask::Titled
                | NSWindowStyleMask::Closable
                | NSWindowStyleMask::Resizable;
            // The controller owns this window, including after a user-initiated close.
            let viewer = unsafe {
                let win = NSWindow::initWithContentRect_styleMask_backing_defer(
                    NSWindow::alloc(mtm),
                    NSRect::new(NSPoint::ZERO, NSSize::new(820., 598.)),
                    style,
                    NSBackingStoreType::Buffered,
                    false,
                );
                win.setReleasedWhenClosed(false);
                win
            };
            viewer.setMinSize(NSSize::new(540., 350.));
            viewer.center();
            viewer
        };
        window.setTitle(&NSString::from_str(&item.name));
        let area = window.contentView().unwrap().bounds();
        let root = NSView::initWithFrame(NSView::alloc(mtm), area);
        let photo = NSImageView::imageViewWithImage(&image.image(mtm), mtm);
        photo.setImageScaling(NSImageScaling::ScaleProportionallyUpOrDown);
        photo.setFrame(NSRect::new(
            NSPoint::new(12., 58.),
            NSSize::new(area.size.width - 24., area.size.height - 70.),
        ));
        photo.setAutoresizingMask(
            NSAutoresizingMaskOptions::ViewWidthSizable
                | NSAutoresizingMaskOptions::ViewHeightSizable,
        );
        root.addSubview(&photo);
        let y = area.size.height - 44.;
        let previous = (0..index).rev().find(|&i| state.files[i].is_image());
        let next = (index + 1..state.files.len()).find(|&i| state.files[i].is_image());
        for (x, title, target, key) in [
            (12., state.tr("Anterior", "Previous"), previous, "\u{f702}"),
            (115., state.tr("Siguiente", "Next"), next, "\u{f703}"),
        ] {
            let button = self.button(
                &root,
                [x, y, 102., 31.],
                title,
                sel!(fileAction:),
                target.unwrap_or(0) * 3,
            );
            button.setEnabled(target.is_some());
            button.setKeyEquivalent(&NSString::from_str(key));
        }
        let open = self.button(
            &root,
            [225., y, 95., 31.],
            state.tr("Abrir", "Open"),
            sel!(fileAction:),
            index * 3 + 1,
        );
        open.setToolTip(Some(&NSString::from_str(&item.path)));
        self.button(
            &root,
            [324., y, 90., 31.],
            "Finder",
            sel!(fileAction:),
            index * 3 + 2,
        );
        let close = self.button(
            &root,
            [area.size.width - 110., y, 98., 31.],
            state.tr("Cerrar", "Close"),
            sel!(closeViewer:),
            0,
        );
        close.setAutoresizingMask(NSAutoresizingMaskOptions::ViewMinXMargin);
        close.setKeyEquivalent(ns_string!("\x1b"));
        window.setContentView(Some(&root));
        window.makeKeyAndOrderFront(None);
        self.ivars().viewer.replace(Some(window));
    }
}
