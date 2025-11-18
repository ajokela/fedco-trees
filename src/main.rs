use anyhow::Result;
use clap::{Parser, Subcommand};
use std::fs;
use std::path::PathBuf;

mod scraper;
mod tree;
mod tui;

use tree::{Tree, TreeFilter};

#[derive(Parser)]
#[command(name = "fedco-trees")]
#[command(about = "Search and filter Fedco Trees catalog", long_about = None)]
struct Cli {
    #[command(subcommand)]
    command: Commands,
}

#[derive(Subcommand)]
enum Commands {
    /// Scrape tree data from Fedco website
    Scrape {
        /// Output file for scraped data
        #[arg(short, long, default_value = "trees.json")]
        output: PathBuf,

        /// Categories to scrape (e.g., apples,pears,cherries)
        #[arg(short, long, value_delimiter = ',')]
        categories: Vec<String>,
    },
    /// Search and filter trees
    Search {
        /// Input file with tree data
        #[arg(short, long, default_value = "trees.json")]
        input: PathBuf,

        /// Filter by USDA hardiness zone (e.g., Z3, Z4)
        #[arg(short, long)]
        zone: Option<String>,

        /// Filter by rootstock size (dwarf, semi-dwarf, standard)
        #[arg(short, long)]
        size: Option<String>,

        /// Filter by category (apple, pear, cherry, etc.)
        #[arg(short, long)]
        category: Option<String>,

        /// Search term to match in name or description
        #[arg(short, long)]
        query: Option<String>,

        /// Filter by season (summer, fall, winter)
        #[arg(long)]
        season: Option<String>,

        /// Maximum price
        #[arg(long)]
        max_price: Option<f32>,

        /// Show full details
        #[arg(short, long)]
        detailed: bool,
    },
    /// Browse trees interactively with TUI
    Browse {
        /// Input file with tree data
        #[arg(short, long, default_value = "trees.json")]
        input: PathBuf,
    },
}

#[tokio::main]
async fn main() -> Result<()> {
    let cli = Cli::parse();

    match cli.command {
        Commands::Scrape { output, categories } => {
            println!("Scraping Fedco Trees catalog...");
            let trees = scraper::scrape_trees(categories).await?;

            let json = serde_json::to_string_pretty(&trees)?;
            fs::write(&output, json)?;

            println!("Scraped {} trees and saved to {}", trees.len(), output.display());
        }
        Commands::Search {
            input,
            zone,
            size,
            category,
            query,
            season,
            max_price,
            detailed,
        } => {
            let data = fs::read_to_string(&input)?;
            let trees: Vec<Tree> = serde_json::from_str(&data)?;

            let filter = TreeFilter {
                zone,
                size,
                category,
                query,
                season,
                max_price,
            };

            let filtered: Vec<&Tree> = trees.iter().filter(|t| filter.matches(t)).collect();

            println!("Found {} matching trees:\n", filtered.len());

            for tree in filtered {
                if detailed {
                    println!("{}", tree.detailed_display());
                } else {
                    println!("{}", tree.summary_display());
                }
            }
        }
        Commands::Browse { input } => {
            let data = fs::read_to_string(&input)?;
            let trees: Vec<Tree> = serde_json::from_str(&data)?;

            tui::run(trees)?;
        }
    }

    Ok(())
}
