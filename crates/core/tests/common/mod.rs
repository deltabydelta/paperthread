//! PDFs written by hand, so every expected position is known in advance.
#![allow(dead_code, reason = "each test file uses a part")]
use paperthread_core::{Library, Reading};
use serde_json::{Value, json};
use tempfile::TempDir;

#[derive(Default)]
pub struct Page<'a> {
    /// x, y from the bottom, text
    pub lines: Vec<(i32, i32, &'a str)>,
    /// PDF commands that are put after the lines, as they are
    pub extra: &'a str,
    pub crop: Option<[i32; 4]>,
    pub rotate: Option<i32>,
}

pub fn page(lines: &[(i32, i32, &'static str)]) -> Page<'static> {
    Page { lines: lines.to_vec(), ..Page::default() }
}

pub fn pdf(pages: &[Page]) -> Vec<u8> {
    let latin = |text: &str| -> Vec<u8> {
        text.chars()
            .map(|c| match c {
                '\u{2014}' => 0x97,
                '\u{2212}' => 0x96,
                c => c as u32 as u8,
            })
            .collect()
    };
    let mut objects: Vec<Vec<u8>> = vec![
        b"<< /Type /Catalog /Pages 2 0 R >>".to_vec(),
        Vec::new(),
        b"<< /Type /Font /Subtype /Type1 /BaseFont /Helvetica /Encoding /WinAnsiEncoding >>".to_vec(),
    ];
    let mut kids = String::new();
    for page in pages {
        let mut body = b"BT /F1 10 Tf\n".to_vec();
        for (x, y, text) in &page.lines {
            let text = text.replace('\\', "\\\\").replace('(', "\\(").replace(')', "\\)");
            body.extend(format!("1 0 0 1 {x} {y} Tm (").bytes());
            body.extend(latin(&text));
            body.extend(b") Tj\n");
        }
        body.extend(page.extra.bytes());
        body.extend(b"ET");
        let mut stream = format!("<< /Length {} >>\nstream\n", body.len()).into_bytes();
        stream.extend(body);
        stream.extend(b"\nendstream");
        objects.push(stream);
        let crop = page.crop.map(|[a, b, c, d]| format!(" /CropBox [{a} {b} {c} {d}]")).unwrap_or_default();
        let turn = page.rotate.map(|r| format!(" /Rotate {r}")).unwrap_or_default();
        objects.push(
            format!(
                "<< /Type /Page /Parent 2 0 R /MediaBox [0 0 600 800]{crop}{turn} /Contents {} 0 R \
                 /Resources << /Font << /F1 3 0 R >> >> >>",
                objects.len()
            )
            .into_bytes(),
        );
        kids += &format!("{} 0 R ", objects.len());
    }
    objects[1] = format!("<< /Type /Pages /Kids [{kids}] /Count {} >>", pages.len()).into_bytes();
    let mut out = b"%PDF-1.4\n".to_vec();
    let mut offsets = Vec::new();
    for (i, object) in objects.iter().enumerate() {
        offsets.push(out.len());
        out.extend(format!("{} 0 obj\n", i + 1).bytes());
        out.extend(object);
        out.extend(b"\nendobj\n");
    }
    let start = out.len();
    out.extend(format!("xref\n0 {}\n0000000000 65535 f \n", objects.len() + 1).bytes());
    offsets.iter().for_each(|o| out.extend(format!("{o:010} 00000 n \n").bytes()));
    out.extend(format!("trailer\n<< /Size {} /Root 1 0 R >>\nstartxref\n{start}\n%%EOF\n", objects.len() + 1).bytes());
    out
}

pub const PAGE_1: &[(i32, i32, &str)] = &[
    (50, 700, "The pressure rose by 1.5 mmHg in every patient of the re-"),
    (50, 686, "modeling group after the operation (n = 11)."),
    (50, 650, "The change in flow was -0.5 litres per minute at rest."),
    (50, 620, "This sentence is printed on two pages of the paper."),
    (50, 500, "Table 2 Pressures before and after"),
    (50, 480, "Mean 20 30"),
];
pub const PAGE_2: &[(i32, i32, &str)] = &[
    (50, 700, "This sentence is printed on two pages of the paper."),
    (50, 660, "We assumed the narrowing was the same in both lungs."),
];

pub struct Desk {
    pub folder: TempDir,
    pub library: Library,
}

pub fn desk() -> Desk {
    let folder = TempDir::new().unwrap();
    let library = Library::new(folder.path().join("knowledge"));
    Desk { folder, library }
}

impl Desk {
    pub fn paper(&self) -> Reading {
        self.library.open_document(&pdf(&[page(PAGE_1), page(PAGE_2)]), "My Paper (2025).pdf", None).unwrap()
    }

    pub fn with(&self, lines: &[(i32, i32, &'static str)]) -> Reading {
        self.library.open_document(&pdf(&[page(lines)]), "other.pdf", None).unwrap()
    }
}

pub fn said() -> Value {
    json!({"kind": "said", "heading": "The pressure went up", "verdict": "correct",
           "points": [{"text": "It rose by 1.5 mmHg.", "quotes": ["The pressure rose by 1.5 mmHg in every patient"]}]})
}

/// The usual note with some fields changed.
pub fn said_with(change: Value) -> Value {
    let mut note = said();
    note.as_object_mut().unwrap().extend(change.as_object().unwrap().clone());
    note
}

pub fn refusal<T>(result: paperthread_core::Result<T>) -> String {
    match result {
        Ok(_) => panic!("this should have been refused"),
        Err(e) => e.to_string(),
    }
}
