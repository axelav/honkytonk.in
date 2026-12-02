use crate::Content;
use anyhow::{Context, Result};
use comrak::{markdown_to_html, Options};
use std::path::{Component, Path};

pub fn parse_markdown(source: &str, relative_path: &Path) -> Result<Content> {
    let (yaml, body) = extract_frontmatter(source)?;
    let path = url_path_from_source(relative_path)?;
    let collection = path[1..]
        .split_once('/')
        .context("Missing collection")?
        .0
        .to_owned();
    Ok(Content {
        frontmatter: yaml_serde::from_str(yaml).context("Invalid frontmatter")?,
        html: render_markdown(body),
        path,
        collection,
    })
}

pub(crate) fn render_markdown(body: &str) -> String {
    let mut options = Options::default();
    options.extension.strikethrough = true;
    options.extension.table = true;
    options.extension.autolink = true;
    // Markdown is maintained in this repository; preserve its authored HTML and embeds.
    options.render.r#unsafe = true;
    markdown_to_html(body, &options)
}

fn extract_frontmatter(source: &str) -> Result<(&str, &str)> {
    let mut lines = source.split_inclusive('\n');
    let opening = lines
        .next()
        .filter(|line| line.trim_end() == "---")
        .context("Missing opening frontmatter delimiter")?;
    let rest = &source[opening.len()..];
    let mut offset = 0;
    for line in lines {
        if line.trim_end() == "---" {
            return Ok((&rest[..offset], &rest[offset + line.len()..]));
        }
        offset += line.len();
    }
    anyhow::bail!("Missing closing frontmatter delimiter")
}

fn url_path_from_source(relative_path: &Path) -> Result<String> {
    anyhow::ensure!(
        relative_path.extension().is_some_and(|ext| ext == "md"),
        "Expected Markdown path"
    );
    let mut url = String::with_capacity(relative_path.as_os_str().len() + 1);
    for component in relative_path.components() {
        let name = match component {
            Component::Normal(name) => name,
            Component::CurDir => continue,
            _ => anyhow::bail!("Expected a relative content path"),
        };
        url.push('/');
        url.push_str(name.to_str().context("Non-UTF-8 content path")?);
    }
    url.truncate(url.len() - ".md".len());
    Ok(url)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn test_extract_frontmatter() {
        let source = r#"---
title: Test Post
published_at: 2024-01-01T12:00:00.000Z
---

# Hello World"#;

        let (fm, body) = extract_frontmatter(source).unwrap();
        assert!(fm.contains("title: Test Post"));
        assert_eq!(body, "\n# Hello World");
    }

    #[test]
    fn test_parse_markdown() {
        let source = r#"---
title: Test Post
published_at: 2024-01-01T12:00:00.000Z
snippet: A test post
---

# Hello World

This is **bold**."#;

        let path = Path::new("places").join("trail").join("day.one.md");
        let content = parse_markdown(source, &path).unwrap();

        assert_eq!(content.frontmatter.title, "Test Post");
        assert_eq!(content.path, "/places/trail/day.one");
        assert_eq!(content.collection, "places");
        assert!(content.html.contains("<strong>bold</strong>"));
    }

    #[test]
    fn renders_gfm_and_trusted_embeds() {
        let source = "---\ntitle: Trip\npublished_at: 2024-01-01\n---\n\
                      | Stop | Map |\n| --- | --- |\n| ~~Pass~~ | https://example.org/map |\n\n\
                      <iframe src=\"/map\"></iframe>\n";
        let html = parse_markdown(source, Path::new("notes/trip.md"))
            .unwrap()
            .html;
        assert!(html.contains("<th>Stop</th>"));
        assert!(html.contains("<td><del>Pass</del></td>"));
        assert!(html
            .contains("<td><a href=\"https://example.org/map\">https://example.org/map</a></td>"));
        assert!(html.contains("<iframe src=\"/map\"></iframe>"));
    }

    fn publication_date(value: &str) -> Result<jiff::Timestamp> {
        let source = format!("---\ntitle: Trip\npublished_at: {value}\n---\n");
        Ok(parse_markdown(&source, Path::new("notes/trip.md"))?
            .frontmatter
            .published_at)
    }

    #[test]
    fn dates_are_midnight_utc_and_timestamps_keep_their_instant() {
        assert_eq!(
            publication_date("2024-02-29").unwrap().to_string(),
            "2024-02-29T00:00:00Z"
        );
        assert_eq!(
            publication_date("2024-03-01T00:30:01.125+01:00")
                .unwrap()
                .to_string(),
            "2024-02-29T23:30:01.125Z"
        );
    }

    #[test]
    fn rejects_invalid_dates_and_incomplete_timestamps() {
        for value in [
            "2023-02-29",
            "2024-03-01T12:30:00",
            "2024-03-01T12Z",
            "2024-03-01T12:30:00-24:00",
        ] {
            assert!(publication_date(value).is_err(), "accepted {value}");
        }
    }
}
