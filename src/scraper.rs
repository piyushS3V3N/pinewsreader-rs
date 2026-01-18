pub struct Article {
    pub title: String,
    pub url: String,
    pub content: String,
}

use std::error::Error;

pub async fn fetch_feed(url: &str) -> Result<Vec<Article>, Box<dyn Error + Send + Sync>> {
    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(30))
        .build()?;
    let response = client.get(url).send().await?.bytes().await?;
    let channel = rss::Channel::read_from(&response[..])?;

    Ok(channel.items().iter().map(|item| {
        Article {
            title: item.title().unwrap_or("Untitled").to_string(),
            url: item.link().unwrap_or("").to_string(),
            content: "Select an article to load...".to_string(),
        }
    }).collect())
}

pub async fn fetch_full_content(url: &str) -> (String, Option<String>) {
    let client = reqwest::Client::builder()
        .timeout(std::time::Duration::from_secs(30))
        .build();
    
    let client = match client {
        Ok(c) => c,
        Err(_) => return ("Error: Failed to create HTTP client".into(), None),
    };
    
    match client.get(url).send().await {
        Ok(res) => match res.text().await {
            Ok(html) => {
                let document = scraper::Html::parse_document(&html);
                
                // Try selectors in order of preference
                let selectors = vec!["article", "main", "#content", ".post-content", "body"];
                let mut content_html = html.clone();

                for selector in selectors {
                    if let Ok(sel) = scraper::Selector::parse(selector) {
                        if let Some(element) = document.select(&sel).next() {
                            content_html = element.inner_html();
                            break;
                        }
                    }
                }

                // Attempt to extract OpenGraph image
                let img_url = if let Some(start) = html.find("property=\"og:image\" content=\"") {
                     let sub = &html[start + 29..];
                     sub.find("\"").map(|end| sub[..end].to_string())
                } else { None };

                // Use a very large width to prevent forced wrapping which breaks markdown structure
                let text = html2text::from_read(content_html.as_bytes(), 10000); 
                (text, img_url)
            }
            Err(_) => ("Error: Failed to read response text".into(), None),
        },
        Err(_) => ("Error: Connection failed".into(), None),
    }
}
