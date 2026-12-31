//! The title of a paper, for a file that comes without a name, such as "1412.6980.pdf".
use crate::pdf;
use crate::text::{PaperText, Word, loose};

/// A line of the first page: its first and last word, and how high its letters are.
struct Line {
    words: (usize, usize),
    top: f32,
    bottom: f32,
    size: f32,
}

/// The title that stands on the first page: the one that the file gives itself, if the page has these words too, or else
/// what is printed in the largest letters.
pub fn of(file: &[u8]) -> Option<String> {
    let (words, own) = pdf::read_start(file).ok()?;
    let last = words.words.len().checked_sub(1)?;
    let titles = titles(&words.words);
    let page = PaperText::new(words);
    let count = |text: &str| text.split_whitespace().filter(|w| w.chars().any(char::is_alphabetic)).count();
    if count(&own) > 1 && loose(&page.display((0, last))).contains(&loose(&own)) {
        return Some(own);
    }
    let titles =
        titles.into_iter().map(|t| (page.display(t.words), t)).filter(|(text, _)| (3..50).contains(&count(text)));
    let (title, line) = titles.reduce(|a, b| if b.1.size > a.1.size { b } else { a })?;
    let others =
        (0..=last).filter(|i| *i < line.words.0 || *i > line.words.1).map(|i| height(&page.words[i])).collect();
    (line.size > 1.1 * middle(others)?).then_some(title)
}

/// Lines below each other in letters of one size belong together.
fn titles(words: &[Word]) -> Vec<Line> {
    let mut titles: Vec<Line> = Vec::new();
    for line in lines(words) {
        match titles.last_mut() {
            Some(above)
                if above.words.1 + 1 == line.words.0
                    && (0.9..1.1).contains(&(line.size / above.size))
                    && (-0.5..1.2).contains(&((line.top - above.bottom) / line.size)) =>
            {
                (above.words.1, above.bottom) = (line.words.1, line.bottom);
            }
            _ => titles.push(line),
        }
    }
    titles
}

fn height(word: &Word) -> f32 {
    word.bounds[3] - word.bounds[1]
}

fn middle(mut values: Vec<f32>) -> Option<f32> {
    values.sort_by(f32::total_cmp);
    values.get(values.len() / 2).copied()
}

fn lines(words: &[Word]) -> Vec<Line> {
    let mut lines = Vec::new();
    let mut first = 0;
    for part in words.chunk_by(|a, b| a.line == b.line) {
        let run = (first, first + part.len() - 1);
        first += part.len();
        let top = part.iter().map(|w| w.bounds[1]).fold(f32::MAX, f32::min);
        let bottom = part.iter().map(|w| w.bounds[3]).fold(0.0, f32::max);
        lines.extend(middle(part.iter().map(height).collect()).map(|size| Line { words: run, top, bottom, size }));
    }
    lines
}
