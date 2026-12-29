//! Tells the code where the PDF engine for this system lies, so that it can be packed into the program.
use std::path::Path;

fn main() {
    let target = std::env::var("TARGET").expect("cargo sets TARGET");
    let file = match target.as_str() {
        t if t.contains("apple") => "libpdfium.dylib",
        t if t.contains("windows") => "pdfium.dll",
        _ => "libpdfium.so",
    };
    let root = Path::new(env!("CARGO_MANIFEST_DIR")).join("../../third_party/pdfium").join(&target);
    let library = root.join(file);
    println!("cargo::rerun-if-changed={}", library.display());
    if !library.is_file() {
        println!("cargo::error=The PDF engine is missing. Run: tools/fetch_pdfium.sh {target}");
        return;
    }
    println!("cargo::rustc-env=PDFIUM_FILE={}", library.canonicalize().expect("it exists").display());
    println!("cargo::rustc-env=PDFIUM_NAME={file}");
}
