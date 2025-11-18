use anyhow::{Context, Result};
use regex::Regex;
use scraper::{Html, Selector};

use crate::tree::{RootstockOption, Tree};

const BASE_URL: &str = "https://fedcoseeds.com/trees";

pub async fn scrape_trees(categories: Vec<String>) -> Result<Vec<Tree>> {
    let mut all_trees = Vec::new();

    let cats = if categories.is_empty() {
        vec![
            "apples".to_string(),
            "pears".to_string(),
            "cherries".to_string(),
            "plums".to_string(),
            "peaches".to_string(),
            "apricots".to_string(),
        ]
    } else {
        categories
    };

    for category in cats {
        println!("Scraping category: {}", category);
        let trees = scrape_category(&category).await?;
        println!("  Found {} trees", trees.len());
        all_trees.extend(trees);
    }

    Ok(all_trees)
}

async fn scrape_category(category: &str) -> Result<Vec<Tree>> {
    let mut trees = Vec::new();
    let mut page = 1;
    let mut seen_urls = std::collections::HashSet::new();

    loop {
        let url = format!("{}/{}?p={}", BASE_URL, category, page);
        println!("  Fetching page {} of {}", page, category);

        let html = fetch_page(&url).await?;
        let product_urls = extract_product_urls(&html, category)?;

        if product_urls.is_empty() {
            break;
        }

        let mut new_urls_found = 0;
        for product_url in product_urls {
            // Skip if we've already scraped this URL
            if seen_urls.contains(&product_url) {
                continue;
            }
            seen_urls.insert(product_url.clone());
            new_urls_found += 1;

            match scrape_product(&product_url, category).await {
                Ok(tree) => trees.push(tree),
                Err(e) => eprintln!("    Error scraping {}: {}", product_url, e),
            }
            tokio::time::sleep(tokio::time::Duration::from_millis(500)).await;
        }

        // If no new URLs were found on this page, we've hit the end
        if new_urls_found == 0 {
            println!("  No new products on page {}, stopping pagination", page);
            break;
        }

        page += 1;

        // Check if there's a next page
        if !has_next_page(&html) {
            break;
        }

        // Safety limit to prevent infinite loops
        if page > 20 {
            println!("  Reached page limit, stopping");
            break;
        }
    }

    Ok(trees)
}

async fn fetch_page(url: &str) -> Result<String> {
    let client = reqwest::Client::builder()
        .user_agent("Mozilla/5.0 (compatible; FedcoTreeBot/1.0)")
        .build()?;

    let response = client.get(url).send().await?;
    let html = response.text().await?;

    Ok(html)
}

fn extract_product_urls(html: &str, category: &str) -> Result<Vec<String>> {
    let document = Html::parse_document(html);

    // Look for product links - they end with a numeric ID
    let link_selector = Selector::parse("a[href*='/trees/']").unwrap();

    // Regex to match product URLs ending with -NNNN (numeric ID)
    let product_url_re = Regex::new(r"/trees/[a-z0-9\-]+-\d{4,}$").unwrap();

    let mut urls = Vec::new();
    let mut seen = std::collections::HashSet::new();

    for element in document.select(&link_selector) {
        if let Some(href) = element.value().attr("href") {
            // Filter for product detail pages - must end with numeric ID
            if product_url_re.is_match(href) {
                let full_url = if href.starts_with("http") {
                    href.to_string()
                } else {
                    format!("https://fedcoseeds.com{}", href)
                };

                if !seen.contains(&full_url) {
                    seen.insert(full_url.clone());
                    urls.push(full_url);
                }
            }
        }
    }

    Ok(urls)
}

fn has_next_page(html: &str) -> bool {
    let document = Html::parse_document(html);

    // Look for pagination next button
    let next_selector = Selector::parse("a.next, a[rel='next'], li.next a").unwrap();

    document.select(&next_selector).next().is_some()
}

async fn scrape_product(url: &str, category: &str) -> Result<Tree> {
    println!("    Scraping: {}", url);

    let html = fetch_page(url).await?;
    let document = Html::parse_document(&html);

    // Extract product ID from URL (e.g., "7204" from "ashmeads-kernel-apple-7204")
    let product_id = extract_product_id(url);

    // Extract product name
    let name = extract_text(&document, "h1.product-name, h1.page-title, .product-title")?;

    // Extract zone
    let zone = extract_zone(&html);

    // Extract season
    let season = extract_season(&html);

    // Extract description
    let description = extract_description(&document);

    // Extract scientific name
    let scientific_name = extract_scientific_name(&html);

    // Extract origin
    let origin = extract_origin(&html);

    // Extract characteristics
    let characteristics = extract_characteristics(&html);

    // Extract rootstock options with pricing
    let rootstock_options = extract_rootstock_options(&html, &product_id);

    Ok(Tree {
        name,
        category: category.to_string(),
        url: url.to_string(),
        zone,
        season,
        description,
        scientific_name,
        origin,
        characteristics,
        rootstock_options,
    })
}

fn extract_product_id(url: &str) -> String {
    // Extract the last number from the URL (e.g., "7204" from "ashmeads-kernel-apple-7204")
    let re = Regex::new(r"-(\d+)$").unwrap();
    re.captures(url)
        .and_then(|cap| cap.get(1))
        .map(|m| m.as_str().to_string())
        .unwrap_or_default()
}

fn extract_text(document: &Html, selector_str: &str) -> Result<String> {
    let selector = Selector::parse(selector_str).unwrap();

    document
        .select(&selector)
        .next()
        .map(|el| el.text().collect::<String>().trim().to_string())
        .context("Element not found")
}

fn extract_zone(html: &str) -> Option<String> {
    let re = Regex::new(r"Z\d+").unwrap();
    re.find(html).map(|m| m.as_str().to_string())
}

fn extract_season(html: &str) -> Option<String> {
    let seasons = ["Summer", "Fall", "Winter", "Spring", "Late summer", "Late fall"];

    for season in seasons {
        if html.contains(season) {
            return Some(season.to_string());
        }
    }

    None
}

fn extract_description(document: &Html) -> String {
    let selectors = [
        ".product-description",
        ".description",
        ".product-details p",
        "div[itemprop='description']",
    ];

    for selector_str in selectors {
        if let Ok(selector) = Selector::parse(selector_str) {
            if let Some(element) = document.select(&selector).next() {
                let text: String = element.text().collect();
                let trimmed = text.trim();
                if !trimmed.is_empty() {
                    return trimmed.to_string();
                }
            }
        }
    }

    "No description available".to_string()
}

fn extract_scientific_name(html: &str) -> Option<String> {
    let re = Regex::new(r"<em>([A-Z][a-z]+ [a-z]+)</em>").unwrap();

    re.captures(html)
        .and_then(|cap| cap.get(1))
        .map(|m| m.as_str().to_string())
}

fn extract_origin(html: &str) -> Option<String> {
    let re = Regex::new(r"Origin[:\s]+([^<\n]+)").unwrap();

    re.captures(html)
        .and_then(|cap| cap.get(1))
        .map(|m| m.as_str().trim().to_string())
}

fn extract_characteristics(html: &str) -> Vec<String> {
    let mut chars = Vec::new();

    let patterns = [
        r"Scab[- ]resistant",
        r"Disease resistant",
        r"Cold hardy",
        r"Heat tolerant",
        r"Self-pollinating",
        r"Biennial bearer",
        r"Annual bearer",
    ];

    for pattern in patterns {
        let re = Regex::new(pattern).unwrap();
        if re.is_match(html) {
            chars.push(pattern.replace(r"\[- \]", "-"));
        }
    }

    chars
}

fn extract_rootstock_options(html: &str, product_id: &str) -> Vec<RootstockOption> {
    let mut options = Vec::new();

    // Strategy: Look for patterns like "A: 1 on standard rootstock" or "C: 1 on M111 semi-dwarfing"
    // followed by a price, then later find the matching cart action

    // First, find all option descriptions with their letter codes and rootstocks
    let option_desc_pattern = Regex::new(r"([A-Z]):\s*\d+\s+on\s+([^$<]+?)[\s\n]*\$(\d+\.\d{2})").unwrap();

    for cap in option_desc_pattern.captures_iter(html) {
        let letter_code = &cap[1];
        let rootstock = cap[2].trim().to_string();
        let price: f32 = cap[3].parse().unwrap_or(0.0);

        // Now look for a cart action with this specific letter code
        let cart_pattern = Regex::new(&format!(r"cart/{}/{}", product_id, letter_code)).unwrap();

        if price > 0.0 && price < 100.0 && cart_pattern.is_match(html) {
            let size_category = determine_size_category(&rootstock);
            let item_code = format!("{}-{}", product_id, letter_code);

            options.push(RootstockOption {
                rootstock,
                size_category,
                height: None,
                price: Some(price),
                item_code: Some(item_code),
            });
        }
    }

    // If the above pattern didn't work, fall back to the old form-based approach
    if options.is_empty() {
        let document = Html::parse_document(html);
        let form_selector = Selector::parse("form, .product-options, .product-variants, .options").unwrap();

        for form in document.select(&form_selector) {
            let form_html = form.html();

            // Look for item code in THIS specific form's cart action URL
            let item_code_re = Regex::new(&format!(r"cart/{}/([A-Z])", product_id)).unwrap();
            let item_code = item_code_re
                .captures(&form_html)
                .map(|cap| format!("{}-{}", product_id, &cap[1]));

            // Find all prices in this form (format: $XX.XX)
            let price_re = Regex::new(r"\$(\d+\.\d{2})").unwrap();
            let mut prices: Vec<f32> = Vec::new();

            for cap in price_re.captures_iter(&form_html) {
                if let Ok(price) = cap[1].parse::<f32>() {
                    // Skip prices that are clearly bulk pricing amounts (over $100)
                    if price < 100.0 {
                        prices.push(price);
                    }
                }
            }

            // Find rootstock mentions - look for complete patterns first
            // Match patterns like "M111 semi-dwarfing", "Bud 118 semi-dwarfing", "standard rootstock", etc.
            let rootstock_re = Regex::new(r"(?:on\s+)?([MG]\d+|Bud\s*\d+)\s*(semi-dwarfing|dwarfing)?(?:\s*rootstock)?|(?:on\s+)?(standard|seedling)\s*rootstock|semi-dwarfing(?:\s*rootstock)?").unwrap();
            let mut rootstocks: Vec<String> = Vec::new();

            for cap in rootstock_re.captures_iter(&form_html) {
                // Reconstruct the full rootstock description
                let full_match = cap.get(0).unwrap().as_str();
                let cleaned = full_match.replace("on ", "").trim().to_string();
                rootstocks.push(cleaned);
            }

            // Try to match prices with rootstocks in THIS form
            if !prices.is_empty() {
                if rootstocks.is_empty() {
                    // No specific rootstock mentioned, assume standard
                    options.push(RootstockOption {
                        rootstock: "Standard".to_string(),
                        size_category: "Standard".to_string(),
                        height: None,
                        price: Some(prices[0]),
                        item_code: item_code.clone(),
                    });
                } else {
                    // Create an option for each unique rootstock found in this form
                    let mut seen_rootstocks = std::collections::HashSet::new();
                    for (i, rootstock) in rootstocks.iter().enumerate() {
                        if !seen_rootstocks.contains(rootstock) {
                            seen_rootstocks.insert(rootstock.clone());
                            let price = prices.get(i).or(prices.first()).copied();
                            let size_category = determine_size_category(rootstock);

                            options.push(RootstockOption {
                                rootstock: rootstock.clone(),
                                size_category,
                                height: None,
                                price,
                                item_code: item_code.clone(),
                            });
                        }
                    }
                }
            }
        }
    }

    // Fallback: search the whole document if nothing found
    if options.is_empty() {
        // Look for any item code in the whole document
        let item_code_re = Regex::new(&format!(r"cart/{}/([A-Z])", product_id)).unwrap();
        let item_code = item_code_re
            .captures(html)
            .map(|cap| format!("{}-{}", product_id, &cap[1]));

        // More strict price pattern - must be $XX.XX format
        let price_re = Regex::new(r"\$(\d+\.\d{2})").unwrap();

        if let Some(cap) = price_re.captures(html) {
            if let Ok(price) = cap[1].parse::<f32>() {
                let rootstock_re = Regex::new(r"(M\d+|M\.?\d+|Bud\d+|Standard|Seedling)").unwrap();
                let rootstock = rootstock_re
                    .find(html)
                    .map(|m| m.as_str().to_string())
                    .unwrap_or_else(|| "Standard".to_string());

                let size_category = determine_size_category(&rootstock);

                options.push(RootstockOption {
                    rootstock,
                    size_category,
                    height: None,
                    price: Some(price),
                    item_code,
                });
            }
        }
    }

    options
}

fn parse_rootstock_from_text(text: &str) -> Option<RootstockOption> {
    let rootstock_re = Regex::new(r"(M\d+|M\.\d+|Bud\d+|Standard|Seedling)").unwrap();
    let price_re = Regex::new(r"\$(\d+\.?\d*)").unwrap();

    let rootstock = rootstock_re.find(text)?.as_str().to_string();

    let price = price_re
        .find(text)
        .and_then(|m| m.as_str()[1..].parse::<f32>().ok());

    let size_category = determine_size_category(&rootstock);

    Some(RootstockOption {
        rootstock,
        size_category,
        height: None,
        price,
        item_code: None,
    })
}

fn determine_size_category(rootstock: &str) -> String {
    let lower = rootstock.to_lowercase();

    // Check for dwarfing rootstocks
    if lower.contains("bud 9") || lower.contains("bud9") ||
       lower.contains("m9") || lower.contains("m.9") ||
       lower.contains("g41") || lower.contains("g.41") ||
       lower.contains("g65") || lower.contains("g.65") {
        return "Dwarf".to_string();
    }

    // Check for semi-dwarfing rootstocks
    if lower.contains("semi-dwarf") || lower.contains("semi-dwarfing") ||
       lower.contains("bud 118") || lower.contains("bud118") ||
       lower.contains("m111") || lower.contains("m.111") ||
       lower.contains("m7") || lower.contains("m.7") ||
       lower.contains("m26") || lower.contains("m.26") ||
       lower.contains("g5") || lower.contains("g.5") ||
       lower.contains("g890") || lower.contains("g.890") ||
       lower.contains("g210") || lower.contains("g.210") ||
       lower.contains("g222") || lower.contains("g.222") {
        return "Semi-Dwarf".to_string();
    }

    // Check for standard rootstocks
    if lower.contains("standard") || lower.contains("seedling") ||
       lower.contains("antonovka") {
        return "Standard".to_string();
    }

    "Unknown".to_string()
}
