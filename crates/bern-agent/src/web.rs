use super::*;
use serde_json::Value;
use std::fmt::Write;

#[derive(Clone, Debug, Serialize, Deserialize)]
pub struct SearchHit {
    pub title: String,
    pub url: String,
    pub snippet: String,
}

/// A host can supply its existing catalog or a custom search service.
/// The provider owns destinations and credentials. Only the query reaches the model interface.
pub trait SearchProvider: Send + Sync {
    fn source(&self) -> &str;
    fn search(&self, query: String, cancel: Cancel) -> Task<'_, Result<Vec<SearchHit>>>;
}

pub struct SearchService {
    base: String,
    wiki: bool,
}
impl SearchService {
    pub fn wikipedia(language: &str) -> Result<Self> {
        if !(2..=16).contains(&language.len())
            || !language
                .bytes()
                .all(|b| b.is_ascii_lowercase() || b == b'-')
        {
            return Err(Error::new(
                "invalid_language",
                "Expected a Wikipedia language code",
            ));
        }
        Ok(Self {
            base: format!("https://{language}.wikipedia.org"),
            wiki: true,
        })
    }
    pub fn searxng(base_url: &str) -> Result<Self> {
        let base = bern_protocol::agent::endpoint(base_url)
            .map_err(|s| Error::new("invalid_endpoint", s))?;
        Ok(Self { base, wiki: false })
    }
    fn query_url(&self, query: &str) -> String {
        let mut encoded = String::new();
        for b in query.bytes() {
            if b.is_ascii_alphanumeric() || b"-._~".contains(&b) {
                encoded.push(b as char);
            } else {
                write!(encoded, "%{b:02X}").unwrap();
            }
        }
        if self.wiki {
            format!(
                "{}/w/api.php?action=query&generator=search&gsrsearch={encoded}&gsrlimit=5&prop=extracts&exintro=1&explaintext=1&exsentences=3&exlimit=5&format=json&formatversion=2&origin=*",
                self.base
            )
        } else {
            format!("{}/search?format=json&q={encoded}", self.base)
        }
    }
    fn hits(&self, data: Value) -> Result<Vec<SearchHit>> {
        let error = || {
            Error::new(
                "invalid_search_response",
                "Search provider returned an unexpected response",
            )
        };
        if data.get("error").is_some() {
            return Err(error());
        }
        if self.wiki && data.get("batchcomplete").is_some() && data.get("query").is_none() {
            return Ok(vec![]);
        }
        let rows = if self.wiki {
            &data["query"]["pages"]
        } else {
            &data["results"]
        };
        let mut rows: Vec<_> = rows.as_array().ok_or_else(error)?.iter().take(20).collect();
        if self.wiki {
            rows.sort_by_key(|r| r["index"].as_u64().unwrap_or(u64::MAX));
        }
        Ok(rows
            .into_iter()
            .filter_map(|row| {
                let (url, snippet) = if self.wiki {
                    (
                        format!("{}/?curid={}", self.base, row["pageid"].as_u64()?),
                        &row["extract"],
                    )
                } else {
                    let url = row["url"].as_str()?;
                    if !(url.starts_with("https://") || url.starts_with("http://")) {
                        return None;
                    }
                    (url.to_owned(), &row["content"])
                };
                Some(SearchHit {
                    title: row["title"].as_str()?.chars().take(256).collect(),
                    url,
                    snippet: snippet.as_str().unwrap_or("").chars().take(1000).collect(),
                })
            })
            .take(5)
            .collect())
    }
}
impl SearchProvider for SearchService {
    fn source(&self) -> &str {
        &self.base
    }
    fn search(&self, query: String, cancel: Cancel) -> Task<'_, Result<Vec<SearchHit>>> {
        Box::pin(
            async move { self.hits(crate::model::web_json(self.query_url(&query), cancel).await?) },
        )
    }
}

/// Validate the address submitted to the provider's fetch API or displayed as a source.
pub(crate) fn public_url(url: &str) -> bool {
    let Some(rest) = url
        .strip_prefix("https://")
        .or_else(|| url.strip_prefix("http://"))
    else {
        return false;
    };
    let authority = rest.split(['/', '?', '#']).next().unwrap_or_default();
    !authority.is_empty()
        && !authority.contains('@')
        && !url
            .chars()
            .any(|c| c.is_control() || c.is_whitespace() || c == '\\')
}
