use crate::Content;
use anyhow::{Context, Result};
use comrak::{markdown_to_html, ComrakOptions};
use std::path::Path;

pub fn parse_markdown(source: &str, relative_path: &Path) -> Result<Content> {
    let (yaml, body) = extract_frontmatter(source)?;
    let path = url_path_from_source(relative_path)?;
    let collection = path[1..]
        .split_once('/')
        .context("Missing collection")?
        .0
        .to_owned();
    Ok(Content {
        frontmatter: serde_yaml::from_str(yaml).context("Invalid frontmatter")?,
        html: render_markdown(body),
        path,
        collection,
    })
}

pub(crate) fn render_markdown(body: &str) -> String {
    let mut options = ComrakOptions::default();
    options.extension.strikethrough = true;
    options.extension.table = true;
    options.extension.autolink = true;
    // Markdown is maintained in this repository; preserve its authored HTML and embeds.
    options.render.unsafe_ = true;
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
    let path = relative_path.to_str().context("Non-UTF-8 content path")?;
    Ok(format!(
        "/{}",
        path.strip_suffix(".md").context("Expected Markdown path")?
    ))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::path::PathBuf;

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

        let path = PathBuf::from("notes/test.md");
        let content = parse_markdown(source, &path).unwrap();

        assert_eq!(content.frontmatter.title, "Test Post");
        assert_eq!(content.path, "/notes/test");
        assert_eq!(content.collection, "notes");
        assert!(content.html.contains("<strong>bold</strong>"));
    }

    #[test]
    fn test_url_path_from_source() {
        assert_eq!(
            url_path_from_source(&PathBuf::from("notes/foo.md")).unwrap(),
            "/notes/foo"
        );
        assert_eq!(
            url_path_from_source(&PathBuf::from("places/bar/index.md")).unwrap(),
            "/places/bar/index"
        );
    }
}
