//! Notes as they are saved, and as a helper hands them in.
use crate::replace::Spot;
use crate::text::Rect;
use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Kind {
    /// Something the reader said, checked.
    Said,
    /// Something the reader did not mention.
    Missed,
    Question,
    Summary,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Serialize, Deserialize)]
#[serde(rename_all = "snake_case")]
pub enum Verdict {
    Correct,
    Partly,
    Wrong,
    /// Only for papers: nothing confirms it and nothing contradicts it.
    NotInPaper,
    /// Only for topics: no source settles it yet.
    Unsure,
}

impl Verdict {
    pub fn words(self) -> &'static str {
        match self {
            Self::Correct => "Correct",
            Self::Partly => "Partly correct",
            Self::Wrong => "Not correct",
            Self::NotInPaper => "Not in the paper",
            Self::Unsure => "Not settled yet",
        }
    }
}

#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
#[serde(tag = "type", rename_all = "snake_case")]
pub enum Link {
    /// The exact words in the PDF.
    Quote {
        page: usize,
        text: String,
        rects: Vec<Rect>,
        /// Another paper of the library, such as papers/smith-2020. None: the paper that is being read.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        paper: Option<String>,
        /// The checksum of the PDF that had it, when another one took its place that does not have it.
        #[serde(default, skip_serializing_if = "Option::is_none")]
        lost: Option<String>,
    },
    /// A figure, table or equation in the PDF.
    Box {
        page: usize,
        label: String,
        rects: Vec<Rect>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        paper: Option<String>,
        #[serde(default, skip_serializing_if = "Option::is_none")]
        lost: Option<String>,
    },
    /// A book or paper found for a topic.
    Source { id: String },
}

impl Link {
    /// The other paper that it points into.
    pub fn paper(&self) -> Option<&str> {
        match self {
            Self::Quote { paper, .. } | Self::Box { paper, .. } => paper.as_deref(),
            Self::Source { .. } => None,
        }
    }

    /// Says that it points into this paper when it names none.
    pub(crate) fn name_paper(&mut self, path: &str) {
        if let Self::Quote { paper: paper @ None, .. } | Self::Box { paper: paper @ None, .. } = self {
            *paper = Some(path.to_owned());
        }
    }

    pub(crate) fn spot(&mut self) -> Option<Spot<'_>> {
        match self {
            Self::Quote { page, text, rects, lost, .. } => Some(Spot::Words { page, rects, text, lost }),
            Self::Box { page, rects, lost, .. } => Some(Spot::Area { page, rects, lost }),
            Self::Source { .. } => None,
        }
    }

    /// It points to words or a figure that the present PDF does not have.
    pub fn is_lost(&self) -> bool {
        matches!(self, Self::Quote { lost: Some(_), .. } | Self::Box { lost: Some(_), .. })
    }
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Point {
    pub text: String,
    /// Not said by the paper or by any source: added by the helper.
    #[serde(default, skip_serializing_if = "std::ops::Not::not")]
    pub outside: bool,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub links: Vec<Link>,
}

/// How often a word was found, for a claim the paper does not mention.
#[derive(Debug, Clone, PartialEq, Serialize, Deserialize)]
pub struct Searched {
    pub term: String,
    pub count: usize,
    /// Empty for a project, where a page number alone says nothing.
    pub pages: Vec<usize>,
    /// Only for a project: the papers that have the word.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub papers: Vec<String>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Note {
    pub id: String,
    pub added: String,
    /// The model or helper that wrote it.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub by: Option<String>,
    pub kind: Kind,
    pub heading: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub verdict: Option<Verdict>,
    pub points: Vec<Point>,
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub searched: Vec<Searched>,
}

/// A book, paper or page that was found for a topic.
#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Source {
    pub id: String,
    pub title: String,
    #[serde(default, skip_serializing_if = "String::is_empty")]
    pub authors: String,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub year: Option<u16>,
    pub url: String,
    /// What it is good for, in one sentence.
    pub why: String,
    /// The program opened the address and found the title there.
    pub confirmed: bool,
}

// ------------------------------------------------------------------------------ what a helper hands in

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct NoteDraft {
    pub kind: Kind,
    pub heading: String,
    pub verdict: Option<Verdict>,
    #[serde(default)]
    pub points: Vec<PointDraft>,
    #[serde(default)]
    pub searched: Vec<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct PointDraft {
    pub text: String,
    #[serde(default)]
    pub quotes: Vec<QuoteDraft>,
    #[serde(default)]
    pub boxes: Vec<BoxDraft>,
    #[serde(default)]
    pub sources: Vec<String>,
    #[serde(default)]
    pub outside: bool,
}

#[derive(Debug, Deserialize)]
#[serde(
    untagged,
    deny_unknown_fields,
    expecting = "a quote is a text, or {\"text\": \"...\", \"page\": 3, \"paper\": \"papers/...\"}"
)]
pub enum QuoteDraft {
    Text(String),
    At {
        text: String,
        #[serde(default)]
        page: Option<usize>,
        #[serde(default)]
        paper: Option<String>,
    },
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct BoxDraft {
    pub page: usize,
    /// Left, top, right, bottom in points.
    #[serde(rename = "box")]
    pub bounds: [f32; 4],
    pub label: String,
    #[serde(default)]
    pub paper: Option<String>,
}

#[derive(Debug, Deserialize)]
#[serde(deny_unknown_fields)]
pub struct SourceDraft {
    pub title: String,
    #[serde(default)]
    pub authors: String,
    pub year: Option<u16>,
    pub url: String,
    pub why: String,
}
