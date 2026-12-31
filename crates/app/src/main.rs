//! Paperthread: one program that is the window, the local pages behind it, and the commands that a helper uses.
/// Prints a line. Who reads it may leave early, which is no fault of this program.
macro_rules! say {
    ($($text:tt)*) => {{
        use std::io::Write;
        if writeln!(std::io::stdout(), $($text)*).is_err() {
            std::process::exit(0);
        }
    }};
}

mod browser;
mod client;
mod commands;
mod desk;
mod errands;
mod extension;
mod helpers;
mod keys;
mod local;
mod mcp;
mod registers;
mod server;
mod service;
mod speech;
mod tools;
mod window;

use clap::{Parser, Subcommand};
use paperthread_core::Library;
use std::path::PathBuf;
use std::process::ExitCode;

/// Read papers, say what you took from them, and let the ideas link up. Without a command it opens the window.
#[derive(Parser)]
#[command(version)]
struct Cli {
    /// The folder that holds all papers, projects, topics and ideas [default: the folder "knowledge" in your home folder]
    #[arg(long, env = "PAPERTHREAD_LIBRARY")]
    library: Option<PathBuf>,
    #[command(subcommand)]
    command: Option<Command>,
}

#[derive(Subcommand)]
pub enum Command {
    /// Open a PDF, or a folder of PDFs as one project. The library keeps its own copies, so the originals can stay where
    /// they are or be deleted
    Open {
        pdf: PathBuf,
        /// A short title, such as "Smith 2020"
        #[arg(long)]
        name: Option<String>,
        #[command(flatten)]
        how: How,
    },
    /// Talk about a topic without a paper
    Topic {
        title: String,
        #[command(flatten)]
        how: How,
    },
    /// Pass on what the reader said somewhere else, such as in a chat, word for word. Text on standard input
    Say { reading: String },
    /// List all papers, projects and topics
    List,
    /// Show or choose the model that helps
    Engine {
        #[command(subcommand)]
        change: Option<EngineChange>,
    },
    /// Run the local pages without a window and print their address
    Serve,
    /// Tell Chrome and Brave where this program is, so that their Paperthread button finds it. The installed app does this by
    /// itself at every start
    Connect {
        /// Only the browser that keeps its things in this folder
        folder: Option<PathBuf>,
    },

    /// Write down the speech in a recording: a WAV file, one channel, 16000 samples of 16 bits a second
    Hear {
        file: PathBuf,
        /// Such as en-US. A language that is not known is recognised by itself
        #[arg(default_value = "en")]
        language: String,
    },

    /// For a program that hosts a model: offer the tools for one reading on standard input and output (MCP)
    Tools {
        reading: String,
        /// Seconds that the tool "wait" waits at a time. Most programs end a tool after ten minutes
        #[arg(long, default_value_t = 540)]
        patience: u64,
    },
    /// For the helper: talk to a model that is only an address
    Talk {
        reading: String,
        #[arg(long)]
        url: String,
        #[arg(long)]
        model: String,
    },
    /// For the helper: print its instructions
    Guide { reading: String },
    /// For the helper: print the list of references and what is known about each
    References { reading: String },
    /// For the helper: get one reference, its PDF when it is free or else its abstract
    Fetch { reading: String, number: usize },
    /// For the helper: list the papers of a project, with the first words of each
    Papers { reading: String },
    /// For the helper: find the papers of a project that have these words
    Look {
        reading: String,
        #[arg(required = true)]
        words: Vec<String>,
    },
    /// For the helper: print the text of a paper
    Text {
        reading: String,
        /// For example 3 or 2-5,8
        #[arg(long)]
        pages: Option<String>,
    },
    /// For the helper: test a quote and print its box
    Find {
        reading: String,
        quote: String,
        #[arg(long)]
        page: Option<usize>,
    },
    /// For the helper: write a page, or a box of it, as a picture
    Picture {
        reading: String,
        page: usize,
        /// Left, top, right, bottom in points
        #[arg(long = "box", num_args = 4, value_names = ["LEFT", "TOP", "RIGHT", "BOTTOM"], allow_negative_numbers = true)]
        part: Option<Vec<f32>>,
    },
    /// For the helper: wait for the reader's words
    Wait {
        reading: String,
        #[arg(long)]
        seconds: Option<u64>,
    },
    /// For the helper: answer on the page, text on standard input
    Reply { reading: String },
    /// For the helper: add notes, JSON on standard input
    Add {
        reading: String,
        /// The reader asked for an overview without reading first
        #[arg(long)]
        reader_asked: bool,
    },
    /// For the helper: answer the reader's comments, below their words on the page, JSON on standard input
    Answer { reading: String },
    /// For the helper: replace one note, JSON on standard input
    Replace { reading: String, note: String },
    /// For the helper: remove one note
    Remove { reading: String, note: String },
    /// Print the notes, the conversation and the proposed ideas
    Notes { reading: String },
    /// Compare every link with the PDF again
    Check { reading: String },
    /// For the helper: search the public register of books and papers
    Search {
        #[arg(required = true)]
        words: Vec<String>,
    },
    /// For the helper: add books, papers or pages to a topic, JSON on standard input
    Source { reading: String },
    /// Print the map of ideas as text
    Ideas,
    /// For the helper: propose ideas for the reader's map, JSON on standard input
    Propose { reading: String },
}

#[derive(clap::Args)]
pub struct How {
    /// Only save it, do not show it
    #[arg(long)]
    no_window: bool,
}

#[derive(Subcommand)]
pub enum EngineChange {
    /// Choose one of the known engines
    Use { key: String },
    /// Use a model by its address: a service, or a program on this computer such as Ollama or LM Studio
    Service {
        /// For example https://api.openai.com/v1 or http://localhost:11434/v1
        url: String,
        /// The model's name, as the service writes it
        model: String,
        /// Read the key of the service from standard input. It is kept outside the library
        #[arg(long)]
        key: bool,
    },
    /// Use any other command. It needs {prompt} where the task goes; {program}, {library}, {folder}, {reading} and
    /// {server} are filled in too
    Set {
        /// The name shown on the pages
        #[arg(long)]
        name: String,
        #[arg(last = true, required = true)]
        command: Vec<String>,
    },
}

fn main() -> ExitCode {
    if extension::is_wanted() {
        let done = extension::serve(&Library::new(Library::default_root()), std::io::stdin(), std::io::stdout());
        return if done.is_ok() { ExitCode::SUCCESS } else { ExitCode::FAILURE };
    }
    let cli = Cli::parse();
    let root = cli.library.unwrap_or_else(Library::default_root);
    let library = Library::new(std::path::absolute(&root).unwrap_or(root));
    let result = match cli.command {
        None => window::open(library, "/"),
        Some(command) => commands::run(library, command),
    };
    match result {
        Ok(()) => ExitCode::SUCCESS,
        Err(problem) => {
            eprintln!("REFUSED: {problem}");
            ExitCode::FAILURE
        }
    }
}
