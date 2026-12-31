//! Documents in memory: opened PDFs, recognised text and what undo needs.

mod excerpt;
mod exports;
mod file_cache;
mod foreign;
mod highlights;
mod history;
mod in_parallel;
mod pdf_cache;
mod pdf_editing;
mod picture_editing;
mod recognized;
mod recognizing;
mod search;
mod sections;
mod without;

pub use excerpt::excerpt;
pub use highlights::highlights;
pub use history::Direction;
pub use search::{search, search_computer};

use file_cache::FileCache;
use foreign::Foreign;
use highlights::MarkedPdf;
use history::Histories;
use pdf_cache::PdfCache;
use recognized::Recognized;
use search::Everywhere;
use sections::KnownText;
use std::{path::PathBuf, sync::Mutex};
use without::Reduced;

pub struct Documents {
    pdfs: PdfCache,
    reduced: Reduced,
    texts: FileCache<KnownText>,
    /// Nothing for one that is locked or cannot be read.
    marked: FileCache<Option<MarkedPdf>>,
    /// What books call their chapters.
    chapters: FileCache<Vec<Option<String>>>,
    foreign: Foreign,
    histories: Mutex<Histories>,
    everywhere: Everywhere,
    pub recognized: Recognized,
}

impl Documents {
    pub fn new(recognized: PathBuf) -> Self {
        Self {
            pdfs: PdfCache::default(),
            reduced: Reduced::default(),
            texts: FileCache::new(KnownText::size),
            marked: FileCache::new(|pdf| pdf.as_ref().map_or(0, MarkedPdf::size) + 40),
            chapters: FileCache::new(|names| names.iter().flatten().map(|name| name.len() + 40).sum::<usize>() + 40),
            foreign: Foreign::default(),
            histories: Mutex::default(),
            everywhere: Everywhere::default(),
            recognized: Recognized::new(recognized),
        }
    }
}
