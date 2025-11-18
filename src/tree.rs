use serde::{Deserialize, Serialize};

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct Tree {
    pub name: String,
    pub category: String,
    pub url: String,
    pub zone: Option<String>,
    pub season: Option<String>,
    pub description: String,
    pub scientific_name: Option<String>,
    pub origin: Option<String>,
    pub characteristics: Vec<String>,
    pub rootstock_options: Vec<RootstockOption>,
}

#[derive(Debug, Clone, Serialize, Deserialize)]
pub struct RootstockOption {
    pub rootstock: String,
    pub size_category: String,
    pub height: Option<String>,
    pub price: Option<f32>,
    pub item_code: Option<String>,
}

pub struct TreeFilter {
    pub zone: Option<String>,
    pub size: Option<String>,
    pub category: Option<String>,
    pub query: Option<String>,
    pub season: Option<String>,
    pub max_price: Option<f32>,
}

impl TreeFilter {
    pub fn matches(&self, tree: &Tree) -> bool {
        if let Some(ref zone) = self.zone {
            if let Some(ref tree_zone) = tree.zone {
                if !tree_zone.to_lowercase().contains(&zone.to_lowercase()) {
                    return false;
                }
            } else {
                return false;
            }
        }

        if let Some(ref size) = self.size {
            let has_size = tree
                .rootstock_options
                .iter()
                .any(|opt| opt.size_category.to_lowercase().contains(&size.to_lowercase()));
            if !has_size {
                return false;
            }
        }

        if let Some(ref category) = self.category {
            if !tree.category.to_lowercase().contains(&category.to_lowercase()) {
                return false;
            }
        }

        if let Some(ref query) = self.query {
            let query_lower = query.to_lowercase();
            let matches = tree.name.to_lowercase().contains(&query_lower)
                || tree.description.to_lowercase().contains(&query_lower)
                || tree
                    .characteristics
                    .iter()
                    .any(|c| c.to_lowercase().contains(&query_lower));
            if !matches {
                return false;
            }
        }

        if let Some(ref season) = self.season {
            if let Some(ref tree_season) = tree.season {
                if !tree_season.to_lowercase().contains(&season.to_lowercase()) {
                    return false;
                }
            } else {
                return false;
            }
        }

        if let Some(max_price) = self.max_price {
            let has_affordable = tree
                .rootstock_options
                .iter()
                .any(|opt| opt.price.map_or(false, |p| p <= max_price));
            if !has_affordable {
                return false;
            }
        }

        true
    }
}

impl Tree {
    pub fn get_product_id(&self) -> Option<String> {
        // Extract product ID from URL (e.g., "7204" from "ashmeads-kernel-apple-7204")
        self.url
            .rsplit('-')
            .next()
            .and_then(|s| s.parse::<u32>().ok())
            .map(|id| id.to_string())
    }

    pub fn summary_display(&self) -> String {
        let zone = self.zone.as_deref().unwrap_or("Unknown");
        let season = self.season.as_deref().unwrap_or("Unknown");

        let sizes: Vec<String> = self
            .rootstock_options
            .iter()
            .map(|opt| opt.size_category.clone())
            .collect();
        let sizes_str = if sizes.is_empty() {
            "Unknown".to_string()
        } else {
            sizes.join(", ")
        };

        let price_range = self.get_price_range();

        format!(
            "{} ({})\n  Zone: {} | Season: {} | Sizes: {} | Price: {}\n  {}\n",
            self.name,
            self.category,
            zone,
            season,
            sizes_str,
            price_range,
            truncate(&self.description, 100)
        )
    }

    pub fn detailed_display(&self) -> String {
        let mut output = String::new();
        output.push_str(&format!("=== {} ===\n", self.name));
        output.push_str(&format!("Category: {}\n", self.category));
        output.push_str(&format!("URL: {}\n", self.url));

        if let Some(ref zone) = self.zone {
            output.push_str(&format!("Hardiness Zone: {}\n", zone));
        }

        if let Some(ref season) = self.season {
            output.push_str(&format!("Season: {}\n", season));
        }

        if let Some(ref scientific) = self.scientific_name {
            output.push_str(&format!("Scientific Name: {}\n", scientific));
        }

        if let Some(ref origin) = self.origin {
            output.push_str(&format!("Origin: {}\n", origin));
        }

        output.push_str(&format!("\nDescription:\n{}\n", self.description));

        if !self.characteristics.is_empty() {
            output.push_str("\nCharacteristics:\n");
            for char in &self.characteristics {
                output.push_str(&format!("  - {}\n", char));
            }
        }

        if !self.rootstock_options.is_empty() {
            output.push_str("\nRootstock Options:\n");
            for opt in &self.rootstock_options {
                output.push_str(&format!(
                    "  {} ({}): ${:.2}",
                    opt.rootstock,
                    opt.size_category,
                    opt.price.unwrap_or(0.0)
                ));
                if let Some(ref height) = opt.height {
                    output.push_str(&format!(" - {}", height));
                }
                if let Some(ref code) = opt.item_code {
                    output.push_str(&format!(" [{}]", code));
                }
                output.push('\n');
            }
        }

        output.push_str("\n");
        output
    }

    pub fn get_price_range(&self) -> String {
        let prices: Vec<f32> = self
            .rootstock_options
            .iter()
            .filter_map(|opt| opt.price)
            .collect();

        if prices.is_empty() {
            return "N/A".to_string();
        }

        let min = prices.iter().cloned().fold(f32::INFINITY, f32::min);
        let max = prices.iter().cloned().fold(f32::NEG_INFINITY, f32::max);

        if (min - max).abs() < 0.01 {
            format!("${:.2}", min)
        } else {
            format!("${:.2} - ${:.2}", min, max)
        }
    }
}

fn truncate(s: &str, max_len: usize) -> String {
    if s.len() <= max_len {
        s.to_string()
    } else {
        // Use char_indices to find a safe boundary
        let mut end = max_len;
        while !s.is_char_boundary(end) && end > 0 {
            end -= 1;
        }
        format!("{}...", &s[..end])
    }
}
