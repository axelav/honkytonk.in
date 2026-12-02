use chrono::{DateTime, Utc};
use serde::{Deserialize, Serialize};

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
    #[serde(skip)]
    pub html: String,
    pub path: String,       // URL path like "/notes/foo"
    pub collection: String, // "notes", "places", "pages"
}
