use crate::{Content, Frontmatter};
use anyhow::{Context, Result};
use comrak::{markdown_to_html, ComrakOptions};
use std::path::Path;

pub fn parse_markdown(source: &str, source_path: &Path) -> Result<Content> {
    // Split frontmatter and body
    let (frontmatter_str, body) = extract_frontmatter(source)?;

    // Parse frontmatter
    let frontmatter: Frontmatter = serde_yaml::from_str(&frontmatter_str)
        .context("Failed to parse frontmatter")?;

    // Render markdown to HTML
    let mut options = ComrakOptions::default();
    options.extension.strikethrough = true;
    options.extension.table = true;
    options.extension.autolink = true;
    let html = markdown_to_html(body, &options);

    // Determine URL path and collection
    let path = url_path_from_source(source_path)?;
    let collection = collection_from_source(source_path)?;

    Ok(Content {
        frontmatter,
        body: body.to_string(),
        html,
        path,
        source_path: source_path.to_path_buf(),
        collection,
    })
}

fn extract_frontmatter(source: &str) -> Result<(String, &str)> {
    let source = source.trim();

    if !source.starts_with("---") {
        anyhow::bail!("Frontmatter must start with ---");
    }

    let after_first = &source[3..];
    let end_idx = after_first.find("\n---")
        .context("Could not find end of frontmatter (expected ---)")?;

    let frontmatter = &after_first[..end_idx];
    let body = &after_first[end_idx + 4..].trim_start();

    Ok((frontmatter.to_string(), body))
}

fn url_path_from_source(source_path: &Path) -> Result<String> {
    // Convert md/notes/foo.md -> /notes/foo
    // Convert md/places/bar/index.md -> /places/bar
    let path_str = source_path.to_str()
        .context("Invalid UTF-8 in path")?;

    let without_md = path_str.strip_prefix("md/")
        .or_else(|| path_str.strip_prefix("./md/"))
        .unwrap_or(path_str);

    let without_ext = without_md.strip_suffix(".md")
        .unwrap_or(without_md);

    let without_index = without_ext.strip_suffix("/index")
        .unwrap_or(without_ext);

    Ok(format!("/{}", without_index))
}

fn collection_from_source(source_path: &Path) -> Result<String> {
    let path_str = source_path.to_str()
        .context("Invalid UTF-8 in path")?;

    if path_str.contains("notes") {
        Ok("notes".to_string())
    } else if path_str.contains("places") {
        Ok("places".to_string())
    } else if path_str.contains("pages") {
        Ok("pages".to_string())
    } else {
        anyhow::bail!("Unknown collection for path: {}", path_str)
    }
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
        assert_eq!(body, "# Hello World");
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

        let path = PathBuf::from("md/notes/test.md");
        let content = parse_markdown(source, &path).unwrap();

        assert_eq!(content.frontmatter.title, "Test Post");
        assert_eq!(content.path, "/notes/test");
        assert_eq!(content.collection, "notes");
        assert!(content.html.contains("<strong>bold</strong>"));
    }

    #[test]
    fn test_url_path_from_source() {
        assert_eq!(
            url_path_from_source(&PathBuf::from("md/notes/foo.md")).unwrap(),
            "/notes/foo"
        );
        assert_eq!(
            url_path_from_source(&PathBuf::from("md/places/bar/index.md")).unwrap(),
            "/places/bar"
        );
    }
}
