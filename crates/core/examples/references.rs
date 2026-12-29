//! How well the lists of references of a whole library are read: cargo run --example references FOLDER [paper]
//! One line for each paper: entries, entries with a year, a DOI, a place that points to them, and the longest one.
use paperthread_core::Library;

fn main() -> paperthread_core::Result<()> {
    let args: Vec<String> = std::env::args().skip(1).collect();
    let library = Library::new(args.first().expect("the folder of a library"));
    for reading in library.readings()? {
        if args.get(1).is_some_and(|name| !reading.name().contains(name.as_str())) {
            continue;
        }
        let found = reading.references()?;
        let share = |n: usize| 100 * n / found.entries.len().max(1);
        let cited = found.entries.iter().filter(|e| found.marks.iter().any(|m| m.entries.contains(&e.number))).count();
        println!(
            "{:44} {} entries {:4} last {:4} dated {:3}% doi {:3}% cited {:3}% marks {:4} longest {}",
            reading.name().chars().take(44).collect::<String>(),
            if found.numbered { "numbered" } else { "by names" },
            found.entries.len(),
            found.entries.last().map_or(0, |e| e.number),
            share(found.entries.iter().filter(|e| e.text.contains("19") || e.text.contains("20")).count()),
            share(found.entries.iter().filter(|e| e.doi.is_some()).count()),
            share(cited),
            found.marks.len(),
            found.entries.iter().map(|e| e.text.len()).max().unwrap_or(0),
        );
        if args.len() > 1 {
            for e in &found.entries {
                let places: Vec<usize> =
                    found.marks.iter().filter(|m| m.entries.contains(&e.number)).map(|m| m.page).collect();
                println!("  [{}] p{} {} | {:?} | cited on {places:?}", e.number, e.page, e.text, e.doi);
            }
        }
    }
    Ok(())
}
