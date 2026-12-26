use crate::review::{self, Item, List, Preview};
use std::{collections::BTreeSet, path::PathBuf, sync::Arc};

#[cfg(target_os = "macos")]
pub const PAGE_SIZE: usize = 40;
pub const DAYS: [u64; 6] = [1, 7, 14, 30, 60, 90];
pub const PAGES: [Option<List>; 4] = [
    None,
    Some(List::Outputs),
    Some(List::Generated),
    Some(List::Orphans),
];

#[derive(Default)]
pub struct Model {
    pub preview: Option<Arc<Preview>>,
    pub page: Option<List>,
    pub files: Vec<Item>,
    pub selected: BTreeSet<usize>,
    pub offset: usize,
    pub busy: bool,
    pub backup: Option<PathBuf>,
    pub days: u64,
    pub en: bool,
    pub extras: bool,
    pub error: Option<String>,
}

impl Model {
    pub fn tr<'a>(&self, es: &'a str, en: &'a str) -> &'a str {
        if self.en {
            en
        } else {
            es
        }
    }

    pub fn rows(&self) -> usize {
        if self.page.is_some() {
            self.files.len()
        } else {
            self.preview.as_ref().map_or(0, |p| p.scan.categories.len())
        }
    }

    pub fn size(&self, index: usize) -> u64 {
        if self.page.is_some() {
            self.files[index].bytes
        } else {
            self.preview.as_ref().unwrap().scan.categories[index].bytes
        }
    }

    pub fn selected_size(&self) -> u64 {
        self.selected.iter().map(|&i| self.size(i)).sum()
    }

    pub fn recommended(&self) -> BTreeSet<usize> {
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

    pub fn category_name<'a>(&self, category: &'a crate::engine::Category) -> &'a str {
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

pub enum Loaded {
    Scan(Preview),
    Files(Vec<Item>),
}

impl Loaded {
    pub fn read(page: Option<List>, days: u64, extras: bool) -> Result<Self, String> {
        match page {
            None => {
                let basic = (!extras).then(review::quick_categories);
                Preview::load(days, basic.as_ref()).map(Loaded::Scan)
            }
            Some(list) => list.load(true, &[]).map(Loaded::Files),
        }
    }
}

impl Model {
    pub fn finish(&mut self, result: Result<Loaded, String>) {
        self.busy = false;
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
                self.preview = Some(Arc::new(preview));
                self.selected = self.recommended();
            }
            Ok(Loaded::Files(files)) => self.files = files,
            Err(error) => self.error = Some(error),
        }
    }
}

impl Item {
    pub fn is_image(&self) -> bool {
        std::path::Path::new(&self.path)
            .extension()
            .and_then(|ext| ext.to_str())
            .is_some_and(|ext| {
                matches!(
                    ext.to_ascii_lowercase().as_str(),
                    "png"
                        | "jpg"
                        | "jpeg"
                        | "gif"
                        | "webp"
                        | "heic"
                        | "heif"
                        | "bmp"
                        | "tif"
                        | "tiff"
                        | "avif"
                )
            })
    }
}
