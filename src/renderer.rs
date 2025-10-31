use crate::Content;
use anyhow::{Context, Result};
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
        let content_type = crate::ContentType::from_path(&content.path);
        let template_name = content_type.template_name();

        let mut context = TeraContext::new();
        context.insert("title", &content.frontmatter.title);
        context.insert(
            "published_at",
            &content.frontmatter.published_at.to_string(),
        );
        context.insert("content", &content.html);
        context.insert("current_path", &content.path);
        context.insert("dev_mode", &self.dev_mode);

        if let Some(ref snippet) = content.frontmatter.snippet {
            context.insert("snippet", snippet);
        }

        self.tera
            .render(template_name, &context)
            .context("Failed to render template")
    }
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::Frontmatter;
    use chrono::{TimeZone, Utc};
    use std::path::PathBuf;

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
            body: "Body".to_string(),
            html: "<p>HTML content</p>".to_string(),
            path: "/notes/test".to_string(),
            source_path: PathBuf::from("md/notes/test.md"),
            collection: "notes".to_string(),
        };

        let html = renderer.render_content(&content).unwrap();
        assert!(html.contains("<p>HTML content</p>"));
        assert!(html.contains("Test"));
    }
}
