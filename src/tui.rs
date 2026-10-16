//! Terminal UI: change language, waveform and volume while playing.

use codebeats::{CodeBeatsEngine, NoteEvent, Waveform, embedded_configs, waveforms};
use ratatui::crossterm::event::{self, Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
use ratatui::layout::{Constraint, Layout};
use ratatui::style::Style;
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Paragraph};
use ratatui::{DefaultTerminal, Frame};
use std::collections::VecDeque;
use std::io;
use std::time::Duration;

const LOG_CAPACITY: usize = 200;
const ROWS: usize = 3;

struct App {
    engine: CodeBeatsEngine,
    languages: Vec<&'static str>,
    language: usize,
    waveforms: Vec<(Waveform, &'static str)>,
    selected: usize,
    log: VecDeque<String>,
    error: Option<String>,
}

pub fn run(engine: CodeBeatsEngine, language: &str) -> io::Result<()> {
    let languages = embedded_configs::get_config_names();
    let language = languages.iter().position(|&l| l == language).unwrap_or(0);
    let waveforms = waveforms::get_all_waveforms()
        .into_iter()
        .filter_map(|(name, description)| Some((name.parse().ok()?, description)))
        .collect();

    let mut app = App {
        engine,
        languages,
        language,
        waveforms,
        selected: 0,
        log: VecDeque::new(),
        error: None,
    };

    let mut terminal = ratatui::init();
    let result = app.run(&mut terminal);
    ratatui::restore();
    result
}

impl App {
    fn run(&mut self, terminal: &mut DefaultTerminal) -> io::Result<()> {
        let mut dirty = true;
        loop {
            for event in self.engine.process_input() {
                if !matches!(event, NoteEvent::Released { .. }) {
                    if self.log.len() == LOG_CAPACITY {
                        self.log.pop_front();
                    }
                    self.log.push_back(event.to_string());
                    dirty = true;
                }
            }

            if dirty {
                terminal.draw(|frame| self.draw(frame))?;
                dirty = false;
            }

            // Doubles as the 10 ms keyboard polling interval
            if event::poll(Duration::from_millis(10))? {
                if let Event::Key(key) = event::read()?
                    && key.kind == KeyEventKind::Press
                    && !self.handle_key(key)
                {
                    return Ok(());
                }
                dirty = true;
            }
        }
    }

    /// Returns false when the user quits
    fn handle_key(&mut self, key: KeyEvent) -> bool {
        match key.code {
            KeyCode::Char('q') | KeyCode::Esc => return false,
            KeyCode::Char('c') if key.modifiers.contains(KeyModifiers::CONTROL) => return false,
            KeyCode::Up | KeyCode::Char('k') => self.selected = (self.selected + ROWS - 1) % ROWS,
            KeyCode::Down | KeyCode::Char('j') => self.selected = (self.selected + 1) % ROWS,
            KeyCode::Left | KeyCode::Char('h') => self.change(-1),
            KeyCode::Right | KeyCode::Char('l') => self.change(1),
            _ => {}
        }
        true
    }

    fn change(&mut self, delta: isize) {
        self.error = None;
        match self.selected {
            0 => {
                self.language = step(self.language, delta, self.languages.len());
                match embedded_configs::load_config(self.languages[self.language]) {
                    Ok(config) => self.engine.set_keyboard_config(config),
                    Err(e) => self.error = Some(e.to_string()),
                }
            }
            1 => {
                let current = self.waveform_index();
                let next = step(current, delta, self.waveforms.len());
                self.engine.set_waveform(self.waveforms[next].0);
            }
            _ => {
                // Work in tenths so repeated steps land exactly on 0.0 and 1.0
                let tenths = (self.engine.config().volume * 10.0).round() as isize + delta;
                self.engine.set_volume(tenths.clamp(0, 10) as f32 / 10.0);
            }
        }
    }

    fn waveform_index(&self) -> usize {
        let current = self.engine.config().waveform;
        self.waveforms
            .iter()
            .position(|(w, _)| *w == current)
            .unwrap_or(0)
    }

    fn draw(&self, frame: &mut Frame) {
        let [settings_area, log_area, help_area] = Layout::vertical([
            Constraint::Length(ROWS as u16 + 2),
            Constraint::Min(3),
            Constraint::Length(1),
        ])
        .areas(frame.area());

        let config = self.engine.config();
        let volume = config.volume;
        let filled = (volume * 10.0).round() as usize;
        let rows = [
            (
                "Language",
                self.languages[self.language].to_string(),
                config.keyboard_config.description.clone(),
            ),
            (
                "Waveform",
                config.waveform.to_string(),
                self.waveforms[self.waveform_index()].1.to_string(),
            ),
            (
                "Volume",
                format!("{}{}", "█".repeat(filled), "░".repeat(10 - filled)),
                format!("{:.0}%", volume * 100.0),
            ),
        ];

        let lines: Vec<Line> = rows
            .into_iter()
            .enumerate()
            .map(|(i, (label, value, description))| {
                let selected = i == self.selected;
                let style = if selected {
                    Style::new().cyan().bold()
                } else {
                    Style::new()
                };
                Line::from(vec![
                    Span::styled(
                        format!("{} {label:<9}", if selected { "›" } else { " " }),
                        style,
                    ),
                    Span::styled(format!("◀ {value:^12} ▶  "), style),
                    Span::styled(description, Style::new().dim()),
                ])
            })
            .collect();
        frame.render_widget(
            Paragraph::new(lines).block(Block::bordered().title(" CodeBeats ")),
            settings_area,
        );

        let visible = log_area.height.saturating_sub(2) as usize;
        let log: Vec<Line> = self
            .log
            .iter()
            .skip(self.log.len().saturating_sub(visible))
            .map(|line| Line::raw(line.as_str()))
            .collect();
        frame.render_widget(
            Paragraph::new(log).block(Block::bordered().title(" Keys ")),
            log_area,
        );

        let help = match &self.error {
            Some(error) => Line::styled(format!(" ✗ {error}"), Style::new().red()),
            None => Line::styled(" ↑↓ select   ←→ change   q quit", Style::new().dim()),
        };
        frame.render_widget(help, help_area);
    }
}

fn step(index: usize, delta: isize, len: usize) -> usize {
    (index as isize + delta).rem_euclid(len as isize) as usize
}
