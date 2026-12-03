use crate::Content;
use anyhow::{Context, Result};
use jiff::{civil::Date, Timestamp};
use tera::{Context as TeraContext, Kwargs, State, Tera, TeraResult};

pub struct Renderer {
    pub tera: Tera,
    pub dev_mode: bool,
}

impl Renderer {
    pub fn new(template_dir: &str) -> Result<Self> {
        Self::with_dev_mode(template_dir, false)
    }

    pub fn with_dev_mode(template_dir: &str, dev_mode: bool) -> Result<Self> {
        let mut tera = Tera::new();
        tera.register_filter("display_date", display_date);
        tera.load_from_glob(&format!("{template_dir}/**/*.html"))
            .context("Failed to load templates")?;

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
                    if let Ok(date) = Date::strptime("%Y-%m-%d", slug) {
                        if slug != "2018-08-18" {
                            context.insert("prev", &date.yesterday().ok());
                        }
                        if slug != "2018-09-16" {
                            context.insert("next", &date.tomorrow().ok());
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

fn display_date(value: &str, _: Kwargs, _: &State) -> TeraResult<String> {
    let timestamp = value.parse::<Timestamp>().map_err(tera::Error::message)?;
    Ok(timestamp.strftime("%B %-d, %Y").to_string())
}

#[cfg(test)]
mod tests {
    use super::*;
    use crate::parse_markdown;
    use std::path::Path;

    #[test]
    fn note_displays_utc_date_and_only_trusts_authored_html() {
        let note = parse_markdown(
            "---\ntitle: '<b>Notes & dates</b>'\npublished_at: 2024-03-01T00:30:00+02:00\n---\n<em>Authored HTML</em>",
            Path::new("notes/test.md"),
        )
        .unwrap();
        let html = Renderer::new("templates")
            .unwrap()
            .render_content(&note)
            .unwrap();

        assert!(html.contains("<time datetime=\"2024-02-29T22:30:00Z\">February 29, 2024</time>"));
        assert!(html.contains("<h2>&lt;b&gt;Notes &amp; dates&lt;/b&gt;</h2>"));
        assert!(html.contains("<em>Authored HTML</em>"));
        assert!(html.contains("href=\"/notes\" aria-current=\"true\" data-ancestor"));
        assert!(html.contains("href=\"/places\" aria-current=\"false\""));
        assert!(!html.contains("/__reload"));
    }

    #[test]
    fn trail_navigation_stops_at_the_first_and_last_day() {
        let renderer = Renderer::new("templates").unwrap();
        let source = "---\ntitle: Trail\npublished_at: 2018-09-01\nsnippet: '<b>Camp</b>'\n---\n";
        for (slug, neighbor, outside) in [
            ("2018-08-18", "2018-08-19", "2018-08-17"),
            ("2018-09-16", "2018-09-15", "2018-09-17"),
        ] {
            let path = format!("places/trans-america-trail/{slug}.md");
            let content = parse_markdown(source, Path::new(&path)).unwrap();
            let html = renderer.render_content(&content).unwrap();
            assert!(html.contains(&format!("href=\"/places/trans-america-trail/{neighbor}\"")));
            assert!(!html.contains(&format!("href=\"/places/trans-america-trail/{outside}\"")));
            assert!(html.contains("<span class=\"snippet\">&lt;b&gt;Camp&lt;/b&gt;</span>"));
        }
    }
}
