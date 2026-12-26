use super::*;
pub fn parse(v: &Value) -> Result<Vec<Media>, EngineError> {
    if let Some(error) = v.get("error") {
        let code = error["code"]
            .as_str()
            .filter(|code| {
                !code.is_empty()
                    && code.len() <= 80
                    && code
                        .bytes()
                        .all(|byte| byte.is_ascii_alphanumeric() || matches!(byte, b'-' | b'_'))
            })
            .unwrap_or("unknown");
        return Err(EngineError::Invalid(format!(
            "Wikimedia API error ({code})"
        )));
    }
    let Some(rows) = v["query"]["pages"].as_object() else {
        return Ok(vec![]);
    };
    // Pages are keyed by page ID; the search rank is in each page's index.
    let mut rows: Vec<_> = rows.values().collect();
    rows.sort_by_key(|row| row["index"].as_u64().unwrap_or(u64::MAX));
    Ok(rows
        .into_iter()
        .filter_map(|row| {
            let ii = row["imageinfo"].as_array()?.first()?;
            let mut m = Media::empty(
                "wikimedia",
                row["pageid"].as_i64()?.to_string(),
                text(row, "title")?,
                media_url(ii, "descriptionurl")?,
            );
            m.preview_url = media_url(ii, "thumburl");
            m.original_url = media_url(ii, "url");
            m.width = number(ii, "width");
            m.height = number(ii, "height");
            m.file_size = ii["size"].as_u64();
            m.format = text(ii, "mime");
            m.published_at = text(ii, "timestamp");
            m.license = text(&ii["extmetadata"]["LicenseShortName"], "value");
            // These two fields contain HTML; clients display plain text.
            m.author = html_text(&ii["extmetadata"]["Artist"], "value");
            m.attribution = html_text(&ii["extmetadata"]["Attribution"], "value");
            m.download_allowed =
                m.license.as_deref().is_some_and(reusable_license) && m.original_url.is_some();
            Some(m)
        })
        .collect())
}
pub async fn search(
    client: &reqwest::Client,
    r: &SearchRequest,
    c: &CancellationToken,
) -> Result<(Vec<Media>, Option<u32>), EngineError> {
    let mut u = network::public_https("https://commons.wikimedia.org/w/api.php")?;
    u.query_pairs_mut()
        .append_pair("action", "query")
        .append_pair("format", "json")
        .append_pair("generator", "search")
        .append_pair("gsrsearch", &r.query)
        .append_pair("gsrnamespace", "6")
        .append_pair("gsrlimit", "24")
        .append_pair("gsroffset", &((r.page - 1) * 24).to_string())
        .append_pair("prop", "imageinfo")
        .append_pair("iiprop", "url|size|mime|timestamp|extmetadata")
        .append_pair("iiurlwidth", "400");
    let v = network::json(client, u, c).await?;
    let next = v.get("continue").is_some().then_some(r.page + 1);
    Ok((parse(&v)?, next))
}
#[cfg(test)]
mod tests {
    use super::*;
    #[test]
    fn reported_mime_and_upload_version_timestamp_are_preserved() {
        let response = serde_json::json!({"query":{"pages":{"1":{"pageid":1,"title":"Example","imageinfo":[{"descriptionurl":"https://example.org/a","mime":"image/png","timestamp":"2026-12-01T10:00:00Z"}]}}}});
        let media = parse(&response).unwrap();
        assert_eq!(media[0].format.as_deref(), Some("image/png"));
        assert_eq!(
            media[0].published_at.as_deref(),
            Some("2026-12-01T10:00:00Z")
        );
    }
    #[test]
    fn search_rank_orders_pages_and_credits_are_plain_text() {
        let page = |id: u32, index: u32, artist: &str| {
            serde_json::json!({"pageid":id,"index":index,"title":format!("File {id}"),"imageinfo":[{
                "descriptionurl":"https://example.org/a",
                "extmetadata":{"Artist":{"value":artist}}
            }]})
        };
        let response = serde_json::json!({"query":{"pages":{
            "1": page(1, 2, "a < b &amp;lt; <br>c"),
            "2": page(2, 1, "<a href=\"//example.org/u\" title=\"User\">Jane&nbsp;<b>D</b>oe</a>\n"),
        }}});
        let media = parse(&response).unwrap();
        assert_eq!(media[0].id, "2");
        assert_eq!(media[0].author.as_deref(), Some("Jane Doe"));
        assert_eq!(media[1].author.as_deref(), Some("a < b &lt; c"));
    }
    #[test]
    fn handles_no_matches() {
        assert!(
            parse(&serde_json::json!({"batchcomplete":""}))
                .unwrap()
                .is_empty()
        );
    }
    #[test]
    fn api_error_is_not_empty_success() {
        let error = parse(&serde_json::json!({"error":{"code":"bad","info":"raw data"}}))
            .unwrap_err()
            .to_string();
        assert!(error.ends_with("Wikimedia API error (bad)"));
    }
}
