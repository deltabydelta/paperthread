//! The core of Paperthread: papers, notes with checked evidence, ideas and their links.
//!
//! Every statement about a paper carries a quote, and a quote that is not in the PDF is refused, whichever model
//! wrote it. Nothing here knows about windows, pages or a certain model.

pub mod cited;
pub mod convert;
pub mod dictionary;
pub mod engine;
pub mod error;
pub mod ideas;
pub mod library;
pub mod markdown;
pub mod notes;
pub mod overview;
pub mod pdf;
pub mod project;
pub mod reading;
pub mod references;
pub mod remarks;
pub mod replace;
pub mod store;
pub mod talk;
pub mod text;
pub mod title;

pub use error::{Error, Result, refuse};
pub use library::Library;
pub use reading::Reading;
