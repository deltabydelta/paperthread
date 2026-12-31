//! Prints the title that is read from each PDF: cargo run -p paperthread-core --example titles -- *.pdf
fn main() {
    for file in std::env::args().skip(1) {
        let title = std::fs::read(&file).ok().and_then(|pdf| paperthread_core::title::of(&pdf));
        println!("{file}\n    {}", title.as_deref().unwrap_or("-"));
    }
}
