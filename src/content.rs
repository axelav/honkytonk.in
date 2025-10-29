use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};
use std::path::PathBuf;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Frontmatter {
    pub title: String,
    pub published_at: DateTime<Utc>,
    #[serde(default)]
    pub snippet: Option<String>,
}

#[derive(Debug, Clone, Serialize)]
pub struct Content {
    pub frontmatter: Frontmatter,
    pub body: String,
    pub html: String,
    pub path: String,          // URL path like "/notes/foo"
    pub source_path: PathBuf,  // Filesystem path to .md file
    pub collection: String,    // "notes", "places", "pages"
}

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ContentType {
    Note,
    Place,
    Page,
}

impl ContentType {
    pub fn from_path(path: &str) -> Self {
        if path.contains("notes") {
            Self::Note
        } else if path.contains("places") {
            Self::Place
        } else {
            Self::Page
        }
    }

    pub fn template_name(&self) -> &str {
        match self {
            Self::Note => "note.html",
            Self::Place => "place.html",
            Self::Page => "page.html",
        }
    }
}
