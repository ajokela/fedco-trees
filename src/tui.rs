use anyhow::Result;
use crossterm::{
    event::{self, DisableMouseCapture, EnableMouseCapture, Event, KeyCode, KeyEventKind, KeyModifiers},
    execute,
    terminal::{disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen},
};
use ratatui::{
    backend::CrosstermBackend,
    layout::{Constraint, Direction, Layout, Rect},
    style::{Color, Modifier, Style},
    text::{Line, Span, Text},
    widgets::{Block, Borders, List, ListItem, ListState, Paragraph, Wrap},
    Frame, Terminal,
};
use std::io;

use crate::tree::{Tree, TreeFilter};

pub struct App {
    trees: Vec<Tree>,
    filtered_trees: Vec<usize>,
    list_state: ListState,
    filter: TreeFilter,
    search_query: String,
    filter_mode: FilterMode,
    input_buffer: String,
    should_quit: bool,
}

#[derive(PartialEq)]
enum FilterMode {
    None,
    Zone,
    Size,
    Category,
    Search,
}

impl App {
    pub fn new(trees: Vec<Tree>) -> Self {
        let filtered_trees: Vec<usize> = (0..trees.len()).collect();
        let mut list_state = ListState::default();
        if !filtered_trees.is_empty() {
            list_state.select(Some(0));
        }

        Self {
            trees,
            filtered_trees,
            list_state,
            filter: TreeFilter {
                zone: None,
                size: None,
                category: None,
                query: None,
                season: None,
                max_price: None,
            },
            search_query: String::new(),
            filter_mode: FilterMode::None,
            input_buffer: String::new(),
            should_quit: false,
        }
    }

    fn apply_filters(&mut self) {
        self.filtered_trees = self
            .trees
            .iter()
            .enumerate()
            .filter(|(_, tree)| self.filter.matches(tree))
            .map(|(i, _)| i)
            .collect();

        if !self.filtered_trees.is_empty() {
            self.list_state.select(Some(0));
        } else {
            self.list_state.select(None);
        }
    }

    fn next(&mut self) {
        if self.filtered_trees.is_empty() {
            return;
        }
        let i = match self.list_state.selected() {
            Some(i) => {
                if i >= self.filtered_trees.len() - 1 {
                    0
                } else {
                    i + 1
                }
            }
            None => 0,
        };
        self.list_state.select(Some(i));
    }

    fn previous(&mut self) {
        if self.filtered_trees.is_empty() {
            return;
        }
        let i = match self.list_state.selected() {
            Some(i) => {
                if i == 0 {
                    self.filtered_trees.len() - 1
                } else {
                    i - 1
                }
            }
            None => 0,
        };
        self.list_state.select(Some(i));
    }

    fn selected_tree(&self) -> Option<&Tree> {
        self.list_state
            .selected()
            .and_then(|i| self.filtered_trees.get(i))
            .and_then(|&idx| self.trees.get(idx))
    }

    fn handle_filter_input(&mut self, key: KeyCode) {
        match key {
            KeyCode::Char(c) => {
                self.input_buffer.push(c);
            }
            KeyCode::Backspace => {
                self.input_buffer.pop();
            }
            KeyCode::Enter => {
                match self.filter_mode {
                    FilterMode::Zone => {
                        self.filter.zone = if self.input_buffer.is_empty() {
                            None
                        } else {
                            Some(self.input_buffer.clone())
                        };
                    }
                    FilterMode::Size => {
                        self.filter.size = if self.input_buffer.is_empty() {
                            None
                        } else {
                            Some(self.input_buffer.clone())
                        };
                    }
                    FilterMode::Category => {
                        self.filter.category = if self.input_buffer.is_empty() {
                            None
                        } else {
                            Some(self.input_buffer.clone())
                        };
                    }
                    FilterMode::Search => {
                        self.filter.query = if self.input_buffer.is_empty() {
                            None
                        } else {
                            Some(self.input_buffer.clone())
                        };
                        self.search_query = self.input_buffer.clone();
                    }
                    FilterMode::None => {}
                }
                self.apply_filters();
                self.filter_mode = FilterMode::None;
                self.input_buffer.clear();
            }
            KeyCode::Esc => {
                self.filter_mode = FilterMode::None;
                self.input_buffer.clear();
            }
            _ => {}
        }
    }
}

pub fn run(trees: Vec<Tree>) -> Result<()> {
    enable_raw_mode()?;
    let mut stdout = io::stdout();
    execute!(stdout, EnterAlternateScreen, EnableMouseCapture)?;
    let backend = CrosstermBackend::new(stdout);
    let mut terminal = Terminal::new(backend)?;

    let mut app = App::new(trees);
    let res = run_app(&mut terminal, &mut app);

    disable_raw_mode()?;
    execute!(
        terminal.backend_mut(),
        LeaveAlternateScreen,
        DisableMouseCapture
    )?;
    terminal.show_cursor()?;

    if let Err(err) = res {
        println!("{err:?}");
    }

    Ok(())
}

fn run_app<B: ratatui::backend::Backend>(
    terminal: &mut Terminal<B>,
    app: &mut App,
) -> io::Result<()> {
    loop {
        terminal.draw(|f| ui(f, app))?;

        if let Event::Key(key) = event::read()? {
            if key.kind == KeyEventKind::Press {
                // Check for Ctrl+C in any mode
                if key.code == KeyCode::Char('c') && key.modifiers.contains(KeyModifiers::CONTROL) {
                    app.should_quit = true;
                } else if app.filter_mode != FilterMode::None {
                    app.handle_filter_input(key.code);
                } else {
                    match key.code {
                        KeyCode::Char('q') => app.should_quit = true,
                        KeyCode::Down | KeyCode::Char('j') => app.next(),
                        KeyCode::Up | KeyCode::Char('k') => app.previous(),
                        KeyCode::Char('z') => {
                            app.filter_mode = FilterMode::Zone;
                            app.input_buffer.clear();
                        }
                        KeyCode::Char('s') => {
                            app.filter_mode = FilterMode::Size;
                            app.input_buffer.clear();
                        }
                        KeyCode::Char('c') => {
                            app.filter_mode = FilterMode::Category;
                            app.input_buffer.clear();
                        }
                        KeyCode::Char('/') => {
                            app.filter_mode = FilterMode::Search;
                            app.input_buffer.clear();
                        }
                        KeyCode::Char('r') => {
                            app.filter = TreeFilter {
                                zone: None,
                                size: None,
                                category: None,
                                query: None,
                                season: None,
                                max_price: None,
                            };
                            app.search_query.clear();
                            app.apply_filters();
                        }
                        KeyCode::Char('o') => {
                            // Open URL in browser
                            if let Some(tree) = app.selected_tree() {
                                let _ = open::that(&tree.url);
                            }
                        }
                        _ => {}
                    }
                }
            }
        }

        if app.should_quit {
            return Ok(());
        }
    }
}

fn ui(f: &mut Frame, app: &mut App) {
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(4),
            Constraint::Min(0),
            Constraint::Length(3),
        ])
        .split(f.area());

    // Header
    let header = create_header(app);
    f.render_widget(header, chunks[0]);

    // Main content
    let content_chunks = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(40), Constraint::Percentage(60)])
        .split(chunks[1]);

    // Tree list
    let items: Vec<ListItem> = app
        .filtered_trees
        .iter()
        .map(|&idx| {
            let tree = &app.trees[idx];
            let zone = tree.zone.as_deref().unwrap_or("?");
            let price_range = tree.get_price_range();

            let content = format!("{} [{}] {}", tree.name, zone, price_range);
            ListItem::new(content)
        })
        .collect();

    let list = List::new(items)
        .block(
            Block::default()
                .borders(Borders::ALL)
                .title(format!("Trees ({}/{})", app.filtered_trees.len(), app.trees.len())),
        )
        .highlight_style(
            Style::default()
                .bg(Color::DarkGray)
                .add_modifier(Modifier::BOLD),
        )
        .highlight_symbol("> ");

    f.render_stateful_widget(list, content_chunks[0], &mut app.list_state);

    // Details panel
    let details = create_details_panel(app);
    f.render_widget(details, content_chunks[1]);

    // Footer
    let footer = create_footer(app);
    f.render_widget(footer, chunks[2]);
}

fn create_header(app: &App) -> Paragraph {
    let mut lines = vec![Line::from(vec![
        Span::styled("Fedco Trees Browser", Style::default().add_modifier(Modifier::BOLD)),
        Span::raw("  "),
        Span::styled(
            format!("({} trees)", app.filtered_trees.len()),
            Style::default().fg(Color::Cyan),
        ),
    ])];

    // Active Filters section
    let mut filter_spans = Vec::new();

    if let Some(ref zone) = app.filter.zone {
        filter_spans.push(Span::styled("Zone: ", Style::default().fg(Color::Gray)));
        filter_spans.push(Span::styled(zone.clone(), Style::default().fg(Color::Green).add_modifier(Modifier::BOLD)));
        filter_spans.push(Span::raw("  "));
    }

    if let Some(ref size) = app.filter.size {
        filter_spans.push(Span::styled("Size: ", Style::default().fg(Color::Gray)));
        filter_spans.push(Span::styled(size.clone(), Style::default().fg(Color::Green).add_modifier(Modifier::BOLD)));
        filter_spans.push(Span::raw("  "));
    }

    if let Some(ref category) = app.filter.category {
        filter_spans.push(Span::styled("Category: ", Style::default().fg(Color::Gray)));
        filter_spans.push(Span::styled(category.clone(), Style::default().fg(Color::Green).add_modifier(Modifier::BOLD)));
        filter_spans.push(Span::raw("  "));
    }

    if !app.search_query.is_empty() {
        filter_spans.push(Span::styled("Search: ", Style::default().fg(Color::Gray)));
        filter_spans.push(Span::styled(app.search_query.clone(), Style::default().fg(Color::Green).add_modifier(Modifier::BOLD)));
    }

    if !filter_spans.is_empty() {
        lines.push(Line::from(filter_spans));
    } else {
        lines.push(Line::from(vec![Span::styled(
            "No active filters",
            Style::default().fg(Color::DarkGray),
        )]));
    }

    Paragraph::new(lines).block(Block::default().borders(Borders::ALL).title("Info"))
}

fn create_details_panel(app: &App) -> Paragraph {
    let text = if let Some(tree) = app.selected_tree() {
        let mut lines = vec![];
        lines.push(Line::from(vec![Span::styled(
            &tree.name,
            Style::default()
                .fg(Color::Green)
                .add_modifier(Modifier::BOLD),
        )]));

        // Show product ID prominently
        if let Some(product_id) = tree.get_product_id() {
            lines.push(Line::from(vec![
                Span::styled("Product ID: ", Style::default().fg(Color::Gray)),
                Span::styled(
                    product_id,
                    Style::default()
                        .fg(Color::Yellow)
                        .add_modifier(Modifier::BOLD),
                ),
            ]));
        }

        // Show URL as a styled link (users can Cmd+Click in most terminals)
        lines.push(Line::from(vec![
            Span::styled("URL: ", Style::default().fg(Color::Gray)),
            Span::styled(
                &tree.url,
                Style::default()
                    .fg(Color::Cyan)
                    .add_modifier(Modifier::UNDERLINED),
            ),
        ]));

        lines.push(Line::from(""));

        lines.push(Line::from(vec![
            Span::styled("Category: ", Style::default().add_modifier(Modifier::BOLD)),
            Span::raw(&tree.category),
        ]));

        if let Some(ref zone) = tree.zone {
            lines.push(Line::from(vec![
                Span::styled("Zone: ", Style::default().add_modifier(Modifier::BOLD)),
                Span::raw(zone),
            ]));
        }

        if let Some(ref season) = tree.season {
            lines.push(Line::from(vec![
                Span::styled("Season: ", Style::default().add_modifier(Modifier::BOLD)),
                Span::raw(season),
            ]));
        }

        lines.push(Line::from(""));
        lines.push(Line::from(vec![Span::styled(
            "Description:",
            Style::default().add_modifier(Modifier::BOLD),
        )]));

        for line in tree.description.lines() {
            lines.push(Line::from(line.trim().to_string()));
        }

        if !tree.rootstock_options.is_empty() {
            lines.push(Line::from(""));
            lines.push(Line::from(vec![Span::styled(
                "Rootstock Options:",
                Style::default().add_modifier(Modifier::BOLD),
            )]));
            for opt in &tree.rootstock_options {
                let price_str = opt
                    .price
                    .map(|p| format!("${:.2}", p))
                    .unwrap_or_else(|| "N/A".to_string());

                let mut line_spans = vec![
                    Span::raw("  "),
                    Span::raw(format!("{} ({}): {}", opt.rootstock, opt.size_category, price_str)),
                ];

                if let Some(ref code) = opt.item_code {
                    line_spans.push(Span::raw(" "));
                    line_spans.push(Span::styled(
                        format!("[{}]", code),
                        Style::default()
                            .fg(Color::Cyan)
                            .add_modifier(Modifier::BOLD),
                    ));
                }

                lines.push(Line::from(line_spans));
            }
        }

        if !tree.characteristics.is_empty() {
            lines.push(Line::from(""));
            lines.push(Line::from(vec![Span::styled(
                "Characteristics:",
                Style::default().add_modifier(Modifier::BOLD),
            )]));
            for char in &tree.characteristics {
                lines.push(Line::from(format!("  • {}", char)));
            }
        }

        Text::from(lines)
    } else {
        Text::from("No tree selected")
    };

    Paragraph::new(text)
        .block(Block::default().borders(Borders::ALL).title("Details"))
        .wrap(Wrap { trim: true })
}

fn create_footer(app: &App) -> Paragraph {
    let text = if app.filter_mode != FilterMode::None {
        let prompt = match app.filter_mode {
            FilterMode::Zone => "Enter zone (e.g., Z3, Z4): ",
            FilterMode::Size => "Enter size (dwarf, semi-dwarf, standard): ",
            FilterMode::Category => "Enter category (apples, pears, etc.): ",
            FilterMode::Search => "Search: ",
            FilterMode::None => "",
        };
        Line::from(vec![
            Span::raw(prompt),
            Span::styled(&app.input_buffer, Style::default().fg(Color::Yellow)),
            Span::styled("█", Style::default().fg(Color::Yellow)),
        ])
    } else {
        Line::from(vec![
            Span::raw("q/Ctrl+C: Quit | "),
            Span::raw("↑↓/j/k: Navigate | "),
            Span::raw("o: Open URL | "),
            Span::raw("z: Zone | "),
            Span::raw("s: Size | "),
            Span::raw("c: Category | "),
            Span::raw("/: Search | "),
            Span::raw("r: Reset"),
        ])
    };

    Paragraph::new(text).block(Block::default().borders(Borders::ALL))
}
