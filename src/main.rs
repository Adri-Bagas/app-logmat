use crossterm::{
    event::{self, DisableMouseCapture, EnableMouseCapture, Event, KeyCode},
    execute,
    terminal::{disable_raw_mode, enable_raw_mode, EnterAlternateScreen, LeaveAlternateScreen},
};
use ratatui::{
    backend::{Backend, CrosstermBackend},
    layout::{Alignment, Constraint, Direction, Layout},
    style::{Color, Modifier, Style},
    text::{Line, Span},
    widgets::{Block, Borders, Cell, List, ListItem, Paragraph, Row, Table},
    Terminal,
};
use serde::{Deserialize, Serialize};
use std::{error::Error, fs::OpenOptions, io};
use textwrap::wrap;
use tui_input::{backend::crossterm::EventHandler, Input};

#[derive(Debug, Serialize, Deserialize, Clone)]
struct Record {
    id: usize,
    nim: String,
    name: String,
    kehadiran: String,
    plagiat: String,
    nyontek: String,
    tugas: String,
    status: String,
}

#[derive(PartialEq)]
enum InputMode {
    Normal,
    Editing,
}

struct App {
    inputs: Vec<Input>,
    active_index: usize,
    input_mode: InputMode,
    history: Vec<Record>,
    quit: bool,
}

impl App {
    fn new() -> App {
        App {
            inputs: vec![
                Input::default(), 
                Input::default(), 
                Input::default(), 
                Input::default(), 
                Input::default(), 
                Input::default(), 
            ],
            active_index: 0,
            input_mode: InputMode::Normal,
            history: load_csv(),
            quit: false,
        }
    }

    fn eval_p(&self) -> bool {
        let val_str = self.inputs[2].value().trim();
        if val_str.is_empty() { return false; }
        let val = val_str.parse::<f32>().unwrap_or(100.0);
        val < 75.0
    }

    fn eval_q(&self) -> bool {
        self.inputs[3].value().to_lowercase().trim() == "y"
    }

    fn eval_r(&self) -> bool {
        self.inputs[4].value().to_lowercase().trim() == "y"
    }

    fn eval_s(&self) -> bool {
        let val_str = self.inputs[5].value().to_lowercase();
        let val = val_str.trim();
        val == "y" || val.is_empty() 
    }

    fn run_inference(&self) -> (String, Vec<String>) {
        let p = self.eval_p();
        let q = self.eval_q();
        let r = self.eval_r();
        let s = self.eval_s();

        let mut path = Vec::new();
        path.push(format!("Fakta: P={}, Q={}, R={}, S={}", p, q, r, s));

        let mut final_status = "Status Aman".to_string();

        if q {
            path.push("Rule 1: Q(T) → Pelanggaran Berat".to_string());
            final_status = "Pelanggaran Berat (Plagiarisme)".to_string();
        } else {
            path.push("Rule 1: Gagal (Q=F)".to_string());
        }

        if r {
            path.push("Rule 2: R(T) → Pelanggaran Berat".to_string());
            if final_status == "Status Aman" {
                final_status = "Pelanggaran Berat (Menyontek)".to_string();
            }
        } else {
            path.push("Rule 2: Gagal (R=F)".to_string());
        }

        if p && !s {
            path.push(format!("Rule 3: P({}) ∧ ¬S({}) → Peringatan", p, !s));
            if final_status == "Status Aman" {
                final_status = "Peringatan Akademik".to_string();
            }
        } else {
            path.push(format!("Rule 3: Gagal (P={} ∧ ¬S={})", p, !s));
        }

        if !q && !r && !(p && !s) {
            path.push("Rule 4: Tdk ada pelanggaran → Aman".to_string());
        } else {
            path.push("Rule 4: Gagal (Ada pelanggaran)".to_string());
        }

        (final_status, path)
    }

    fn save_current(&mut self) {
        let (status, _) = self.run_inference();
        let next_id = self.history.last().map(|rec| rec.id + 1).unwrap_or(1);
        let record = Record {
            id: next_id,
            nim: self.inputs[0].value().to_string(),
            name: self.inputs[1].value().to_string(),
            kehadiran: self.inputs[2].value().to_string(),
            plagiat: self.inputs[3].value().to_string(),
            nyontek: self.inputs[4].value().to_string(),
            tugas: self.inputs[5].value().to_string(),
            status,
        };

        append_csv(&record);
        self.history.push(record);

        for input in &mut self.inputs {
            input.reset();
        }
        self.active_index = 0;
        self.input_mode = InputMode::Normal;
    }
}

fn load_csv() -> Vec<Record> {
    let mut history = Vec::new();
    if let Ok(mut rdr) = csv::Reader::from_path("data.csv") {
        for result in rdr.deserialize() {
            if let Ok(record) = result {
                history.push(record);
            }
        }
    }
    history
}

fn append_csv(record: &Record) {
    let file_exists = std::path::Path::new("data.csv").exists();
    if let Ok(file) = OpenOptions::new()
        .write(true)
        .create(true)
        .append(true)
        .open("data.csv")
    {
        let mut wtr = csv::WriterBuilder::new()
            .has_headers(!file_exists)
            .from_writer(file);

        let _ = wtr.serialize(record);
        let _ = wtr.flush();
    }
}

fn main() -> Result<(), Box<dyn Error>> {
    enable_raw_mode()?;
    let mut stdout = io::stdout();
    execute!(stdout, EnterAlternateScreen, EnableMouseCapture)?;
    let backend = CrosstermBackend::new(stdout);
    let mut terminal = Terminal::new(backend)?;

    let mut app = App::new();
    let res = run_app(&mut terminal, &mut app);

    disable_raw_mode()?;
    execute!(
        terminal.backend_mut(),
        LeaveAlternateScreen,
        DisableMouseCapture
    )?;
    terminal.show_cursor()?;

    if let Err(err) = res {
        println!("{:?}", err)
    }

    Ok(())
}

fn run_app<B: Backend>(terminal: &mut Terminal<B>, app: &mut App) -> io::Result<()>
where
    io::Error: From<<B as Backend>::Error>,
{
    loop {
        terminal.draw(|f| ui(f, app))?;

        if let Event::Key(key) = event::read()? {
            match app.input_mode {
                InputMode::Normal => match key.code {
                    KeyCode::Char('q') => app.quit = true,
                    KeyCode::Char('i') | KeyCode::Enter => app.input_mode = InputMode::Editing,
                    _ => {}
                },
                InputMode::Editing => match key.code {
                    KeyCode::Esc => app.input_mode = InputMode::Normal,
                    KeyCode::Up => app.active_index = app.active_index.saturating_sub(1),
                    KeyCode::Down => {
                        if app.active_index < 5 {
                            app.active_index += 1;
                        }
                    }
                    KeyCode::Enter => {
                        if app.active_index < 5 {
                            app.active_index += 1;
                        } else {
                            app.save_current();
                        }
                    }
                    _ => {
                        let mut valid = true;
                        if let KeyCode::Char(c) = key.code {
                            if app.active_index == 2 {
                                if !c.is_ascii_digit() && c != '.' {
                                    valid = false;
                                }
                            } else if app.active_index >= 3 {
                                let c_lower = c.to_ascii_lowercase();
                                if c_lower != 'y' && c_lower != 'n' {
                                    valid = false;
                                }
                            }
                        }
                        
                        if valid {
                            app.inputs[app.active_index].handle_event(&Event::Key(key));
                        }
                    }
                },
            }
        }
        if app.quit {
            return Ok(());
        }
    }
}

fn ui(f: &mut ratatui::Frame, app: &App) {
    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(3),  
            Constraint::Length(11), 
            Constraint::Min(13),    
            Constraint::Length(3),
        ])
        .split(f.area());

    let header_text = if app.input_mode == InputMode::Normal {
        "Sistem Deteksi Pelanggaran | [i] Isi Data Form | [q] Keluar"
    } else {
        "Mode Edit | [Up/Down] Pindah Baris | [Enter] Lanjut/Simpan | [Esc] Batal"
    };
    let header = Paragraph::new(header_text)
        .style(Style::default().fg(Color::Yellow).add_modifier(Modifier::BOLD))
        .block(Block::default().borders(Borders::ALL).title("Navigasi"));
    f.render_widget(header, chunks[0]);

    let main_chunks = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(40), Constraint::Percentage(60)])
        .split(chunks[1]);

    let items: Vec<ListItem> = app.inputs.iter().enumerate().map(|(i, input)| {
        let label = match i {
            0 => "NIM",
            1 => "Nama",
            2 => "(P) Kehadiran (%)",
            3 => "(Q) Plagiat (y/n)",
            4 => "(R) Menyontek (y/n)",
            5 => "(S) Tugas Tepat (y/n)",
            _ => "",
        };
        let style = if app.input_mode == InputMode::Editing && app.active_index == i {
            Style::default().fg(Color::Cyan).add_modifier(Modifier::BOLD)
        } else {
            Style::default()
        };
        let cursor = if app.input_mode == InputMode::Editing && app.active_index == i { "▶" } else { " " };
        ListItem::new(format!("{} {:<20}: {}", cursor, label, input.value())).style(style)
    }).collect();

    let input_list = List::new(items)
        .block(Block::default().title("Input Data").borders(Borders::ALL));
    f.render_widget(input_list, main_chunks[0]);

    let (status, path) = app.run_inference();

    let result_chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([Constraint::Length(4), Constraint::Min(5)])
        .split(main_chunks[1]);

    let status_color = match status.as_str() {
        "Status Aman" => Color::Green,
        "Peringatan Akademik" => Color::Yellow,
        _ => Color::Red,
    };

    let output_ui = Paragraph::new(Line::from(vec![
        Span::styled("Diagnosis Status: ", Style::default()),
        Span::styled(status, Style::default().fg(status_color).add_modifier(Modifier::BOLD)),
    ]))
    .block(Block::default().title("Output Hasil Akhir").borders(Borders::ALL));
    f.render_widget(output_ui, result_chunks[0]);

    let path_items: Vec<ListItem> = path.into_iter().map(ListItem::new).collect();
    let reasoning_ui = List::new(path_items)
        .block(Block::default().title("Inference Engine & Reasoning Path").borders(Borders::ALL));
    f.render_widget(reasoning_ui, result_chunks[1]);

    let bottom_chunks = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(40), Constraint::Percentage(60)])
        .split(chunks[2]);

    let rule_block = Block::default()
        .title("Manajemen Rule & Keterangan")
        .borders(Borders::ALL);
    let rule_inner_area = rule_block.inner(bottom_chunks[0]);
    f.render_widget(rule_block, bottom_chunks[0]);

    let rules = vec![
        Line::from(Span::styled("Keterangan Variabel & Status:", Style::default().add_modifier(Modifier::BOLD))),
        Line::from(" P: Hadir <75%  | K1: Berat (Plagiat)"),
        Line::from(" Q: Plagiat     | K2: Berat (Nyontek)"),
        Line::from(" R: Nyontek     | K3: Peringatan"),
        Line::from(" S: Tepat Waktu | K4: Status Aman"),
        Line::from(""),
        Line::from(Span::styled("Basis Aturan (Rule):", Style::default().add_modifier(Modifier::BOLD))),
        Line::from(" R1: Q → K1"),
        Line::from(" R2: R → K2"),
        Line::from(" R3: (P ∧ ¬S) → K3"),
        Line::from(" R4: ¬(Q ∨ R ∨ (P ∧ ¬S)) → K4"),
    ];

    let vert_layout = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Min(0),
            Constraint::Length(11), 
            Constraint::Min(0),
        ])
        .split(rule_inner_area);

    let horz_layout = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([
            Constraint::Min(0),
            Constraint::Length(38), 
            Constraint::Min(0),
        ])
        .split(vert_layout[1]);

    let rules_ui = Paragraph::new(rules);
    f.render_widget(rules_ui, horz_layout[1]);

    let header_cells = ["ID", "NIM", "Nama", "Hadir(%)", "P", "Q", "R", "S", "Status"]
        .into_iter()
        .map(|h| Cell::from(h).style(Style::default().fg(Color::Cyan)));
    let table_header = Row::new(header_cells)
        .style(Style::default().add_modifier(Modifier::BOLD))
        .height(1)
        .bottom_margin(1);

    let rows = app.history.iter().rev().map(|item| {
        let name_lines = wrap(&item.name, 14);
        let status_lines = wrap(&item.status, 20);
        let height = name_lines.len().max(status_lines.len()).max(1) as u16;

        let cells = vec![
            Cell::from(item.id.to_string()),
            Cell::from(item.nim.clone()),
            Cell::from(name_lines.join("\n")),
            Cell::from(item.kehadiran.clone()),
            Cell::from(if item.kehadiran.parse::<f32>().unwrap_or(100.0) < 75.0 { "Y" } else { "N" }),
            Cell::from(item.plagiat.clone()),
            Cell::from(item.nyontek.clone()),
            Cell::from(item.tugas.clone()),
            Cell::from(status_lines.join("\n")),
        ];
        Row::new(cells).height(height)
    });

    let table = Table::new(rows, [
        Constraint::Length(4),  
        Constraint::Length(10), 
        Constraint::Length(14), 
        Constraint::Length(8),  
        Constraint::Length(3), 
        Constraint::Length(3), 
        Constraint::Length(3), 
        Constraint::Length(3), 
        Constraint::Min(20),    
    ])
    .header(table_header)
    .column_spacing(2)
    .block(Block::default().borders(Borders::ALL).title("Database Riwayat (CSV)"));
    
    f.render_widget(table, bottom_chunks[1]);

    let mut k1 = 0;
    let mut k2 = 0;
    let mut k3 = 0;
    let mut k4 = 0;

    for r in &app.history {
        match r.status.as_str() {
            "Pelanggaran Berat (Plagiarisme)" => k1 += 1,
            "Pelanggaran Berat (Menyontek)" => k2 += 1,
            "Peringatan Akademik" => k3 += 1,
            "Status Aman" => k4 += 1,
            _ => {}
        }
    }

    let total = k1 + k2 + k3 + k4;

    let summary_block = Block::default()
        .title(format!("Summary Distribusi K-Type (Total: {})", total))
        .borders(Borders::ALL);
    let inner_area = summary_block.inner(chunks[3]);
    f.render_widget(summary_block, chunks[3]);

    if total > 0 {
        let constraints = [
            Constraint::Ratio(k1 as u32, total as u32),
            Constraint::Ratio(k2 as u32, total as u32),
            Constraint::Ratio(k3 as u32, total as u32),
            Constraint::Ratio(k4 as u32, total as u32),
        ];

        let bar_chunks = Layout::default()
            .direction(Direction::Horizontal)
            .constraints(constraints)
            .split(inner_area);

        if k1 > 0 {
            let p = Paragraph::new(format!("K1: {}", k1))
                .alignment(Alignment::Center)
                .style(Style::default().bg(Color::Red).fg(Color::White).add_modifier(Modifier::BOLD));
            f.render_widget(p, bar_chunks[0]);
        }
        if k2 > 0 {
            let p = Paragraph::new(format!("K2: {}", k2))
                .alignment(Alignment::Center)
                .style(Style::default().bg(Color::Magenta).fg(Color::White).add_modifier(Modifier::BOLD));
            f.render_widget(p, bar_chunks[1]);
        }
        if k3 > 0 {
            let p = Paragraph::new(format!("K3: {}", k3))
                .alignment(Alignment::Center)
                .style(Style::default().bg(Color::Yellow).fg(Color::Black).add_modifier(Modifier::BOLD));
            f.render_widget(p, bar_chunks[2]);
        }
        if k4 > 0 {
            let p = Paragraph::new(format!("K4: {}", k4))
                .alignment(Alignment::Center)
                .style(Style::default().bg(Color::Green).fg(Color::Black).add_modifier(Modifier::BOLD));
            f.render_widget(p, bar_chunks[3]);
        }
    } else {
        let p = Paragraph::new("Belum ada data")
            .alignment(Alignment::Center)
            .style(Style::default().fg(Color::DarkGray));
        f.render_widget(p, inner_area);
    }
}