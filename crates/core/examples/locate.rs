//! For the comparison with another PDF reader (tools/referee.py): where does this program find each quote?
//! Reads one JSON list per line, [page, quote], and writes the places of the quote on that page.
use paperthread_core::{pdf, text::PaperText};
use std::io::{BufRead, Write};

fn main() -> Result<(), Box<dyn std::error::Error>> {
    let file = std::env::args().nth(1).ok_or("usage: locate file.pdf < quotes")?;
    let text = PaperText::new(pdf::read_words(file.as_ref())?);
    let mut out = std::io::BufWriter::new(std::io::stdout().lock());
    writeln!(out, "{}", serde_json::to_string(&text.pages)?)?;
    for line in std::io::stdin().lock().lines() {
        let (page, quote): (usize, String) = serde_json::from_str(&line?)?;
        let places = text.runs(&quote, Some(page)).into_iter().map(|r| text.place(r));
        let places: Vec<_> = places.map(|p| (p.text, p.rects)).collect();
        writeln!(out, "{}", serde_json::to_string(&places)?)?;
    }
    Ok(())
}
