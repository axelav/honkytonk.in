use jiff::{civil::Date, tz::Offset, Timestamp};
use serde::{de, Deserialize, Deserializer, Serialize};
use std::fmt;

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Frontmatter {
    pub title: String,
    #[serde(deserialize_with = "deserialize_published_at")]
    pub published_at: Timestamp,
    #[serde(default)]
    pub snippet: Option<String>,
}

fn deserialize_published_at<'de, D: Deserializer<'de>>(
    deserializer: D,
) -> Result<Timestamp, D::Error> {
    struct PublishedAt;

    impl de::Visitor<'_> for PublishedAt {
        type Value = Timestamp;

        fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
            f.write_str("a YYYY-MM-DD date or RFC 3339 timestamp")
        }

        fn visit_str<E: de::Error>(self, value: &str) -> Result<Timestamp, E> {
            let invalid = || E::invalid_value(de::Unexpected::Str(value), &self);
            let bytes = value.as_bytes();
            if bytes.get(4) != Some(&b'-') || bytes.get(7) != Some(&b'-') {
                return Err(invalid());
            }
            // Jiff's ISO parser also accepts abbreviated times and can extract
            // a Date from a full datetime. Don't silently discard either part.
            match bytes.get(10..) {
                Some([]) => value
                    .parse::<Date>()
                    .and_then(|date| Offset::UTC.to_timestamp(date.at(0, 0, 0, 0)))
                    .map_err(E::custom),
                Some([b'T' | b't', _, _, b':', _, _, b':', _, _, suffix @ ..])
                    if rfc3339_suffix(suffix) =>
                {
                    value.parse().map_err(E::custom)
                }
                _ => Err(invalid()),
            }
        }
    }

    deserializer.deserialize_str(PublishedAt)
}

fn rfc3339_suffix(suffix: &[u8]) -> bool {
    let fraction = match suffix {
        [fraction @ .., b'Z' | b'z'] => fraction,
        [fraction @ .., b'+' | b'-', h1, h2, b':', _, _] if [*h1, *h2] < *b"24" => fraction,
        _ => return false,
    };
    fraction.is_empty()
        || matches!(fraction, [b'.', digits @ ..] if !digits.is_empty() && digits.iter().all(u8::is_ascii_digit))
}

#[derive(Debug, Clone, Serialize)]
pub struct Content {
    pub frontmatter: Frontmatter,
    #[serde(skip)]
    pub html: String,
    pub path: String,       // URL path like "/notes/foo"
    pub collection: String, // "notes", "places", "pages"
}
