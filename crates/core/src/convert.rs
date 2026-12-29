//! Turns a document of another kind into a PDF. Everything else in this program knows only PDFs, so a quote from a
//! Word file is found, marked and linked in the same way as one from a paper.
//!
//! To add a kind: give it a variant, recognise it in [`Kind::of`] and make its PDF in [`Kind::to_pdf`].
use crate::error::{Result, refuse};
use markdown2pdf::config::ConfigSource;
use markdown2pdf::fonts::FontConfig;
use office2pdf::config::{ConvertOptions, Format};
use regex::Regex;
use std::io::{Cursor, Read, Write};
use zip::write::SimpleFileOptions;
use zip::{ZipArchive, ZipWriter};

const MOST_TEXT: usize = 5_000_000;
/// The layout of a deeply nested table needs more than a usual thread has.
const STACK: usize = 64 << 20;
/// For letters that the usual font does not have, the first of these that a system knows.
const MORE_FONTS: [&str; 4] = ["Arial Unicode MS", "Microsoft YaHei", "Noto Sans CJK SC", "DejaVu Sans"];
const STYLE: &str = include_str!("markdown.toml");
const SPACED: &str = "[paragraph]\nmargin_after_pt = 8.0\n";
/// Every line is a paragraph here, and an empty one a rule that is not seen, because the converter leaves out empty
/// paragraphs. It is as high as a line: 11.5 points times 1.45.
const LINES: &str = "[paragraph]\nmargin_after_pt = 0.0\n[horizontal_rule]\ncolor = \"#FFFFFF\"\nthickness_pt = 0.1\n\
                     margin_before_pt = 8.3\nmargin_after_pt = 8.3\n";
const PROSE: [&str; 3] = ["", "txt", "text"];

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Pdf,
    Word,
    Slides,
    Markdown,
    /// Text that is shown as it is, in lines of any length.
    Prose,
    /// Data or code, in which every space counts.
    Code,
}

impl Kind {
    /// What the content is. Only for text the name decides, because Markdown and data are text too.
    pub fn of(bytes: &[u8], file: &str) -> Result<Self> {
        let has = |part: &[u8]| bytes.windows(part.len()).any(|w| w == part);
        if bytes[..bytes.len().min(1024)].windows(4).any(|w| w == b"%PDF") {
            return Ok(Self::Pdf);
        }
        let extension = extension(file);
        if extension == "pdf" {
            return refuse(format!("{file} is not a PDF"));
        }
        if bytes.starts_with(b"PK\x03\x04") && has(b"word/document.xml") {
            return Ok(Self::Word);
        }
        if bytes.starts_with(b"PK\x03\x04") && has(b"ppt/presentation.xml") {
            return Ok(Self::Slides);
        }
        if bytes.starts_with(b"\xD0\xCF\x11\xE0") || bytes.starts_with(b"{\\rtf") {
            return refuse(format!(
                "{file} has an old format or a password. Save it as .docx, .pptx or PDF and open that file."
            ));
        }
        if text(bytes).is_none() {
            return refuse(format!("{file} is not a PDF, Word, PowerPoint, Markdown or text file"));
        }
        Ok(match extension.as_str() {
            "md" | "markdown" => Self::Markdown,
            other if PROSE.contains(&other) => Self::Prose,
            _ => Self::Code,
        })
    }

    /// The extension that a file of this kind should have. Text keeps its own.
    pub fn extension(self, file: &str) -> String {
        match self {
            Self::Pdf => "pdf".into(),
            Self::Word => "docx".into(),
            Self::Slides => "pptx".into(),
            Self::Markdown | Self::Prose | Self::Code => {
                Some(extension(file)).filter(|e| !e.is_empty()).unwrap_or("txt".into())
            }
        }
    }

    /// The PDF, made on a thread of its own: a converter that breaks on a strange file must not take the program along.
    pub fn to_pdf(self, bytes: &[u8], file: &str) -> Result<Vec<u8>> {
        let bytes = bytes.to_vec();
        let work = std::thread::Builder::new().stack_size(STACK).spawn(move || self.convert(&bytes));
        let made =
            work.map_err(|e| e.to_string()).and_then(|w| w.join().unwrap_or_else(|_| Err("it is damaged".into())));
        made.or_else(|why| refuse(format!("{file} could not be read: {why}")))
    }

    fn convert(self, bytes: &[u8]) -> std::result::Result<Vec<u8>, String> {
        let written = || match text(bytes) {
            Some(text) if text.len() > MOST_TEXT => Err("it is too long".to_owned()),
            text => text.ok_or_else(|| "it is no text".to_owned()),
        };
        match self {
            Self::Pdf => Ok(bytes.to_vec()),
            Self::Word => office(&without_bookmarks(bytes).unwrap_or_else(|| bytes.to_vec()), Format::Docx),
            Self::Slides => office(bytes, Format::Pptx),
            Self::Markdown => typeset(written()?, SPACED),
            Self::Prose => typeset(as_it_is(&written()?), LINES),
            Self::Code => typeset(fenced(&written()?), SPACED),
        }
    }
}

/// In small letters, and only when it is a plain one, because it becomes a part of a file name.
fn extension(file: &str) -> String {
    let extension = file.rsplit_once('.').map(|(_, e)| e.to_lowercase()).unwrap_or_default();
    let plain = extension.len() <= 10 && extension.chars().all(|c| c.is_ascii_alphanumeric());
    if plain { extension } else { String::new() }
}

/// The name of a file without its extension.
pub fn stem(file: &str) -> &str {
    let cut = file.len() - extension(file).len();
    if cut < file.len() { file[..cut].trim_end_matches('.') } else { file }
}

/// The words of a text file, or None for a file of another kind.
fn text(bytes: &[u8]) -> Option<String> {
    let pairs = |read: fn([u8; 2]) -> u16| -> Option<String> {
        let units: Vec<u16> = bytes[2..].as_chunks().0.iter().map(|pair| read(*pair)).collect();
        String::from_utf16(&units).ok()
    };
    let text = match bytes {
        [0xFF, 0xFE, ..] => pairs(u16::from_le_bytes)?,
        [0xFE, 0xFF, ..] => pairs(u16::from_be_bytes)?,
        _ => std::str::from_utf8(bytes).ok()?.trim_start_matches('\u{feff}').to_owned(),
    };
    let strange = |c: char| c.is_control() && !matches!(c, '\n' | '\r' | '\t' | '\u{c}');
    (!text.contains(strange)).then(|| text.replace("\r\n", "\n").replace(['\r', '\u{c}'], "\n"))
}

fn office(bytes: &[u8], format: Format) -> std::result::Result<Vec<u8>, String> {
    office2pdf::convert_bytes(bytes, format, &ConvertOptions::default()).map(|r| r.pdf).map_err(|e| e.to_string())
}

fn typeset(markdown: String, more_style: &str) -> std::result::Result<Vec<u8>, String> {
    let fonts = FontConfig::new().with_fallback_fonts(MORE_FONTS);
    let style = format!("{STYLE}\n{more_style}");
    markdown2pdf::parse_into_bytes(markdown, ConfigSource::Embedded(&style), Some(&fonts)).map_err(|e| e.to_string())
}

/// Markdown that shows exactly this text: no sign has a meaning, and every line stays a line. It needs [`LINES`].
fn as_it_is(text: &str) -> String {
    let mut out = String::with_capacity(text.len() * 5 / 4);
    for line in text.lines().map(|l| l.replace('\t', "    ")) {
        let words = line.trim_start();
        if words.is_empty() {
            out += "***\n\n";
            continue;
        }
        out += &"&nbsp;".repeat(line.len() - words.len());
        for c in words.trim_end().chars() {
            if c.is_ascii_punctuation() {
                out.push('\\');
            }
            out.push(c);
        }
        out += "\n\n";
    }
    out
}

fn fenced(text: &str) -> String {
    let longest = text.split(|c| c != '`').map(str::len).max().unwrap_or(0);
    let fence = "`".repeat(longest.max(2) + 1);
    // an empty line would be left out
    let lines: Vec<&str> = text.lines().map(|l| if l.trim().is_empty() { "\u{a0}" } else { l }).collect();
    format!("{fence}\n{}\n{fence}\n", lines.join("\n"))
}

/// office2pdf 0.12.1 counts bookmarks between paragraphs as paragraphs, and then puts equations into the wrong place or
/// leaves them out (seen on 2026-12-27 with a file that pandoc wrote). They show nothing, so they are taken out.
fn without_bookmarks(docx: &[u8]) -> Option<Vec<u8>> {
    let bookmark = Regex::new(r"<w:bookmark(Start|End)\b[^>]*/>").ok()?;
    let mut from = ZipArchive::new(Cursor::new(docx)).ok()?;
    let mut to = ZipWriter::new(Cursor::new(Vec::with_capacity(docx.len())));
    for n in 0..from.len() {
        let mut part = from.by_index(n).ok()?;
        if part.name().ok()? != "word/document.xml" {
            to.raw_copy_file(part).ok()?;
            continue;
        }
        let mut xml = String::new();
        part.read_to_string(&mut xml).ok()?;
        to.start_file("word/document.xml", SimpleFileOptions::default()).ok()?;
        to.write_all(bookmark.replace_all(&xml, "").as_bytes()).ok()?;
    }
    Some(to.finish().ok()?.into_inner())
}
