//! Reading a PDF with PDFium, the PDF engine of the Chrome browser. It is packed into the program.
use crate::error::{Error, Result, refuse};
use crate::store;
use crate::text::{Word, Words};
use pdfium_render::prelude::*;
use std::path::{Path, PathBuf};
use std::sync::OnceLock;

static LIBRARY: &[u8] = include_bytes!(env!("PDFIUM_FILE"));
const NAME: &str = env!("PDFIUM_NAME");

fn bad(problem: PdfiumError) -> Error {
    Error::Pdf(match problem {
        PdfiumError::PdfiumLibraryInternalError(PdfiumInternalError::PasswordError) => {
            "it is locked with a password".into()
        }
        PdfiumError::PdfiumLibraryInternalError(PdfiumInternalError::FormatError) => "it is not a valid PDF".into(),
        other => format!("{other:?}"),
    })
}

fn engine() -> Result<&'static Pdfium> {
    static ENGINE: OnceLock<std::result::Result<Pdfium, String>> = OnceLock::new();
    ENGINE
        .get_or_init(|| {
            let file = library_file().map_err(|e| e.to_string())?;
            Pdfium::bind_to_library(&file).map(Pdfium::new).map_err(|e| format!("{}: {e:?}", file.display()))
        })
        .as_ref()
        .map_err(|e| Error::Pdf(format!("the PDF engine did not start. {e}")))
}

/// The engine as a file, which the system needs to load it: beside the program, in the Mac app around it, or unpacked into
/// the cache folder. The app must hold it. macOS marks every file as "from the web" that a program writes after a browser has
/// started it, as Chrome does for its Paperthread button, and refuses to load such an engine.
fn library_file() -> Result<PathBuf> {
    let program = std::env::current_exe().and_then(|p| p.canonicalize()).unwrap_or_default();
    let folder = program.parent().unwrap_or(Path::new(""));
    if let Some(file) = [folder.join(NAME), folder.join("../Frameworks").join(NAME)].into_iter().find(|f| f.is_file()) {
        return Ok(file);
    }
    let folder =
        dirs::cache_dir().unwrap_or_else(std::env::temp_dir).join("paperthread").join(&store::sha256(LIBRARY)[..16]);
    let file = folder.join(NAME);
    if std::fs::metadata(&file).is_ok_and(|m| m.len() == LIBRARY.len() as u64) {
        return Ok(file);
    }
    store::make_folder(&folder)?;
    store::write(&file, LIBRARY)?;
    Ok(file)
}

/// From PDF space (origin at the bottom left of the sheet) to the visible page (origin at its top left).
struct Visible {
    crop: [f32; 4], // left, bottom, right, top
    turn: PdfPageRenderRotation,
}

impl Visible {
    fn of(page: &PdfPage) -> Result<Self> {
        let bounds = page.boundaries().bounding().map_err(bad)?.bounds;
        Ok(Self {
            crop: [bounds.left().value, bounds.bottom().value, bounds.right().value, bounds.top().value],
            turn: page.rotation().map_err(bad)?,
        })
    }

    fn point(&self, x: f32, y: f32) -> (f32, f32) {
        let [left, bottom, right, top] = self.crop;
        match self.turn {
            PdfPageRenderRotation::None => (x - left, top - y),
            PdfPageRenderRotation::Degrees90 => (y - bottom, x - left),
            PdfPageRenderRotation::Degrees180 => (right - x, y - bottom),
            PdfPageRenderRotation::Degrees270 => (top - y, right - x),
        }
    }

    fn rect(&self, r: PdfRect) -> [f32; 4] {
        let (ax, ay) = self.point(r.left().value, r.bottom().value);
        let (bx, by) = self.point(r.right().value, r.top().value);
        [ax.min(bx), ay.min(by), ax.max(bx), ay.max(by)]
    }
}

/// One printed character.
struct Glyph {
    sign: char,
    bounds: [f32; 4],
    size: f32,
    /// Height of the line it stands on, from the top of the page.
    base: f32,
}

impl Glyph {
    /// On another line, or beyond a gap. A word that is split at a line end comes from the engine without a break.
    fn is_far_from(&self, other: &Self) -> bool {
        let (a, b) = (self.bounds, other.bounds);
        let gap = (a[0] - b[2]).max(b[0] - a[2]).max(a[1] - b[3]).max(b[1] - a[3]);
        gap > 0.5 * self.size.max(other.size).max(1.0)
    }

    /// Raised or lowered beside another character, as in 10³ or a reference mark. Small capitals are not.
    fn is_shifted_from(&self, other: &Self) -> bool {
        let (small, large) = (self.size.min(other.size), self.size.max(other.size));
        small < 0.88 * large && (self.base - other.base).abs() > 0.08 * large
    }
}

/// Puts characters together to words, lines and blocks.
#[derive(Default)]
struct Builder {
    out: Words,
    word: Vec<Glyph>,
}

fn overlap(a: [f32; 4], b: [f32; 4]) -> f32 {
    let height = (a[3] - a[1]).min(b[3] - b[1]).max(0.1);
    (a[3].min(b[3]) - a[1].max(b[1])) / height
}

impl Builder {
    fn add(&mut self, glyph: Glyph) {
        if self.word.last().is_some_and(|last| glyph.is_far_from(last) || glyph.is_shifted_from(last)) {
            self.end_word();
        }
        self.word.push(glyph);
    }

    fn end_word(&mut self) {
        let word = std::mem::take(&mut self.word);
        let around = |a: [f32; 4], b: [f32; 4]| [a[0].min(b[0]), a[1].min(b[1]), a[2].max(b[2]), a[3].max(b[3])];
        let Some(bounds) = word.iter().map(|g| g.bounds).reduce(around) else { return };
        let text: String = word.iter().map(|g| g.sign).collect();
        let page = self.out.pages.len();
        let (mut line, mut block) = (1, 1);
        if let Some(last) = self.out.words.last() {
            (line, block) = (last.line, last.block);
            let same_line = last.page == page && overlap(last.bounds, bounds) >= 0.4 && bounds[0] > last.bounds[0];
            if !same_line {
                line += 1;
                let height = last.bounds[3] - last.bounds[1];
                let step = bounds[1] - last.bounds[3];
                if last.page != page || step > 0.7 * height || bounds[1] < last.bounds[1] {
                    block += 1;
                }
            }
        }
        self.out.words.push(Word { page, bounds, text, line, block });
    }
}

/// Every word of a PDF with its place, in points from the top left corner of the visible page.
pub fn read_words(file: &Path) -> Result<Words> {
    words_of(&engine()?.load_pdf_from_file(file, None).map_err(bad)?, usize::MAX)
}

/// The words of the first page, and the title that the file gives itself.
pub fn read_start(pdf: &[u8]) -> Result<(Words, String)> {
    let document = engine()?.load_pdf_from_byte_slice(pdf, None).map_err(bad)?;
    let own = document.metadata().get(PdfDocumentMetadataTagType::Title);
    Ok((words_of(&document, 1)?, own.map(|tag| tag.value().trim().to_owned()).unwrap_or_default()))
}

fn words_of(document: &PdfDocument, pages: usize) -> Result<Words> {
    let mut builder = Builder::default();
    for page in document.pages().iter().take(pages) {
        builder.out.pages.push([page.width().value, page.height().value]);
        let visible = Visible::of(&page)?;
        let text = page.text().map_err(bad)?;
        for char in text.chars().iter() {
            let sign = match char.unicode_char() {
                // an accent that is printed on its own can stand anywhere in the text; the letter is enough
                Some('\u{a8}' | '\u{af}' | '\u{b4}' | '\u{b8}' | '\u{2c6}'..='\u{2dd}') => continue,
                Some('\u{2}' | '\u{fffe}') => '-', // how the engine writes a hyphen at a line end
                Some(c) if !c.is_whitespace() && !c.is_control() => c,
                _ => {
                    builder.end_word();
                    continue;
                }
            };
            let (Ok(mut bounds), Ok((x, y))) = (char.loose_bounds(), char.origin()) else { continue };
            let mut size = char.scaled_font_size().value;
            if size < 0.25 * bounds.height().value {
                // some old files give a size near zero, and a box ten times too high
                bounds = char.tight_bounds().unwrap_or(bounds);
                size = bounds.height().value;
            }
            let base = visible.point(x.value, y.value).1;
            builder.add(Glyph { sign, bounds: visible.rect(bounds), size, base });
        }
        builder.end_word();
    }
    Ok(builder.out)
}

/// The colour of the pen on the pages too.
const PEN: image::Rgb<u8> = image::Rgb([142, 48, 116]);

/// Draws lines of the pen, whose points are fractions of the page, about two points wide.
fn draw(picture: &mut image::RgbImage, lines: &[Vec<[f32; 2]>], scale: f32) {
    let (w, h) = (picture.width() as f32, picture.height() as f32);
    let mut dot = |x: f32, y: f32| {
        for (dx, dy) in (-2..=2).flat_map(|dx| (-2..=2).map(move |dy| (dx as f32, dy as f32))) {
            let (px, py) = ((x + dx).round(), (y + dy).round());
            if dx.hypot(dy) <= scale && (0.0..w).contains(&px) && (0.0..h).contains(&py) {
                picture.put_pixel(px as u32, py as u32, PEN);
            }
        }
    };
    for line in lines {
        let points: Vec<(f32, f32)> = line.iter().map(|[x, y]| (x * w, y * h)).collect();
        for (a, b) in points.iter().zip(points.iter().skip(1).chain(points.last())) {
            let steps = (b.0 - a.0).abs().max((b.1 - a.1).abs()).ceil().max(1.0);
            for k in 0..=steps as usize {
                let t = k as f32 / steps;
                dot(a.0 + t * (b.0 - a.0), a.1 + t * (b.1 - a.1));
            }
        }
    }
}

/// A picture of a page with one pixel per point, or of a part of it with two pixels per point. `pen` are the lines that
/// the reader wrote on it by hand.
pub fn picture(file: &Path, page: usize, part: Option<[f32; 4]>, pen: &[Vec<[f32; 2]>], out: &Path) -> Result<()> {
    let document = engine()?.load_pdf_from_file(file, None).map_err(bad)?;
    let index = page.checked_sub(1).and_then(|p| p.try_into().ok());
    let Some(sheet) = index.and_then(|p| document.pages().get(p).ok()) else {
        return refuse(format!("The paper has no page {page}"));
    };
    let scale = if part.is_some() { 2.0 } else { 1.0 };
    let config = PdfRenderConfig::new().set_target_width((sheet.width().value * scale).round() as i32);
    let mut picture = sheet.render_with_config(&config).map_err(bad)?.as_image().map_err(bad)?;
    if !pen.is_empty() {
        let mut coloured = picture.to_rgb8();
        draw(&mut coloured, pen, scale);
        picture = coloured.into();
    }
    if let Some([left, top, right, bottom]) = part {
        let [x, y, r, b] = [left, top, right, bottom].map(|v| (v * scale).round().max(0.0) as u32);
        if r <= x || b <= y {
            return refuse("A box is left, top, right, bottom, from the top left corner of the page");
        }
        picture = picture.crop_imm(x, y, r - x, b - y);
    }
    picture.save_with_format(out, image::ImageFormat::Png).map_err(|e| Error::Pdf(format!("{}: {e}", out.display())))
}
