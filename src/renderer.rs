use crate::Content;
use anyhow::{Context, Result};
use chrono::NaiveDate;
use tera::{Context as TeraContext, Tera};

pub struct Renderer {
    pub tera: Tera,
    pub dev_mode: bool,
}

impl Renderer {
    pub fn new(template_dir: &str) -> Result<Self> {
        Self::with_dev_mode(template_dir, false)
    }

    pub fn with_dev_mode(template_dir: &str, dev_mode: bool) -> Result<Self> {
        let pattern = format!("{}/**/*.html", template_dir);
        let tera = Tera::new(&pattern).context("Failed to load templates")?;

        Ok(Self { tera, dev_mode })
    }

    pub fn render_content(&self, content: &Content) -> Result<String> {
        let mut context = TeraContext::new();
        context.insert("title", &content.frontmatter.title);
        context.insert("content", &content.html);
        context.insert("current_path", &content.path);
        context.insert("dev_mode", &self.dev_mode);

        let template_name = match content.collection.as_str() {
            "notes" => {
                context.insert("published_at", &content.frontmatter.published_at);
                "note.html"
            }
            "places" => {
                context.insert("snippet", &content.frontmatter.snippet);
                if let Some(slug) = content.path.strip_prefix("/places/trans-america-trail/") {
                    if let Ok(date) = slug.parse::<NaiveDate>() {
                        if slug != "2018-08-18" {
                            context.insert("prev", &date.pred_opt());
                        }
                        if slug != "2018-09-16" {
                            context.insert("next", &date.succ_opt());
                        }
                    }
                    "trail.html"
                } else {
                    "place.html"
                }
            }
            "pages" => "page.html",
            collection => anyhow::bail!("Unknown content collection: {collection}"),
        };

        self.tera
            .render(template_name, &context)
            .with_context(|| format!("Failed to render {template_name} for {}", content.path))
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Frontmatter;
    use chrono::{TimeZone, Utc};

    #[test]
    fn test_renderer_loads_templates() {
        let result = Renderer::new("templates");
        assert!(result.is_ok());
    }

    #[test]
    fn test_render_content() {
        let renderer = Renderer::new("templates").unwrap();

        let content = Content {
            frontmatter: Frontmatter {
                title: "Test".to_string(),
                published_at: Utc.with_ymd_and_hms(2024, 1, 1, 0, 0, 0).unwrap(),
                snippet: None,
            },
            html: "<p>HTML content</p>".to_string(),
            path: "/notes/test".to_string(),
            collection: "notes".to_string(),
        };

        let html = renderer.render_content(&content).unwrap();
        assert!(html.contains("<p>HTML content</p>"));
        assert!(html.contains("Test"));
    }
}
