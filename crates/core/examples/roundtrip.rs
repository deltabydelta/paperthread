//! Copies passages from the text that a helper reads and looks for them again. Every one must be found, except those
//! that begin or end at a dash, which can be the middle of a word.
//!     cargo run --release -p paperthread-core --example roundtrip -- papers/*.pdf
use paperthread_core::{pdf, text::PaperText};

const DASHES: [char; 5] = ['-', '\u{2010}', '\u{2212}', '\u{2013}', '\u{2014}'];

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let (mut asked, mut lost) = (0, 0);
    for file in std::env::args().skip(1) {
        let start = std::time::Instant::now();
        let text = PaperText::new(pdf::read_words(file.as_ref())?);
        let seconds = start.elapsed().as_secs_f32();
        for page in 1..=text.pages.len() {
            let printed = text.page_text(page);
            let words: Vec<&str> = printed.split_whitespace().collect();
            for part in words.windows(11).step_by(7) {
                let quote = part.join(" ");
                if quote.starts_with(DASHES) || quote.ends_with(DASHES) {
                    continue;
                }
                asked += 1;
                if text.runs(&quote, Some(page)).is_empty() {
                    lost += 1;
                    println!("  page {page}: {quote:?}");
                }
            }
        }
        println!("{seconds:.2} s, {} pages, {file}", text.pages.len());
    }
    println!("{lost} of {asked} passages lost");
    if lost == 0 { Ok(()) } else { Err("some were not found".into()) }
}
