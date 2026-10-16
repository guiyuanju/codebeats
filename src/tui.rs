//! Terminal UI: an oscilloscope of the output and a one-line settings bar.

use codebeats::{CodeBeatsEngine, NoteEvent, Waveform, embedded_configs, waveforms};
use ratatui::crossterm::event::{self, Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
use ratatui::layout::{Alignment, Constraint, Layout, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::symbols::Marker;
use ratatui::text::{Line, Span};
use ratatui::widgets::canvas::{self, Canvas};
use ratatui::{DefaultTerminal, Frame};
use std::io;
use std::time::{Duration, Instant};

const FRAME_TIME: Duration = Duration::from_millis(16);
const MESSAGE_TIME: Duration = Duration::from_secs(3);
/// Samples shown in the oscilloscope, about 25 ms at 48 kHz
const SCOPE_WINDOW: usize = 1200;
const SETTINGS: usize = 3;

const ACCENT: Color = Color::Green;
const DIM: Color = Color::DarkGray;

struct App {
    engine: CodeBeatsEngine,
    languages: Vec<&'static str>,
    language: usize,
    waveforms: Vec<Waveform>,
    selected: usize,
    /// Smoothed vertical range of the oscilloscope, so quiet notes stay visible
    scope_range: f32,
    /// Shown in place of the key hints until it expires
    message: Option<(String, Instant)>,
}

pub fn run(engine: CodeBeatsEngine, language: &str) -> io::Result<()> {
    let languages = embedded_configs::get_config_names();
    let language = languages.iter().position(|&l| l == language).unwrap_or(0);
    let waveforms = waveforms::get_all_waveforms()
        .into_iter()
        .filter_map(|(name, _)| name.parse().ok())
        .collect();

    let mut app = App {
        engine,
        languages,
        language,
        waveforms,
        selected: 0,
        scope_range: 0.2,
        message: None,
    };

    let mut terminal = ratatui::init();
    let result = app.run(&mut terminal);
    ratatui::restore();
    result
}

impl App {
    fn run(&mut self, terminal: &mut DefaultTerminal) -> io::Result<()> {
        let mut last_draw = Instant::now() - FRAME_TIME;
        loop {
            for event in self.engine.process_input() {
                if matches!(event, NoteEvent::EasterEgg) {
                    self.show("おっぽこ こっぽこ すってんてん 💨".to_string());
                }
            }

            if last_draw.elapsed() >= FRAME_TIME {
                terminal.draw(|frame| self.draw(frame))?;
                last_draw = Instant::now();
            }

            // Doubles as the 10 ms keyboard polling interval
            if event::poll(Duration::from_millis(10))?
                && let Event::Key(key) = event::read()?
                && key.kind == KeyEventKind::Press
                && !self.handle_key(key)
            {
                return Ok(());
            }
        }
    }

    fn show(&mut self, message: String) {
        self.message = Some((message, Instant::now() + MESSAGE_TIME));
    }

    /// Returns false when the user quits
    fn handle_key(&mut self, key: KeyEvent) -> bool {
        match key.code {
            KeyCode::Char('q') | KeyCode::Esc => return false,
            KeyCode::Char('c') if key.modifiers.contains(KeyModifiers::CONTROL) => return false,
            KeyCode::Left | KeyCode::Char('h') => self.selected = step(self.selected, -1, SETTINGS),
            KeyCode::Right | KeyCode::Char('l') | KeyCode::Tab => {
                self.selected = step(self.selected, 1, SETTINGS)
            }
            KeyCode::Up | KeyCode::Char('k') => self.change(1),
            KeyCode::Down | KeyCode::Char('j') => self.change(-1),
            _ => {}
        }
        true
    }

    /// Up (+1) moves to the previous list entry or raises the volume
    fn change(&mut self, delta: isize) {
        match self.selected {
            0 => {
                self.language = step(self.language, -delta, self.languages.len());
                match embedded_configs::load_config(self.languages[self.language]) {
                    Ok(config) => self.engine.set_keyboard_config(config),
                    Err(e) => self.show(format!("error: {e}")),
                }
            }
            1 => {
                let next = step(self.waveform_index(), -delta, self.waveforms.len());
                self.engine.set_waveform(self.waveforms[next]);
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
            .position(|w| *w == current)
            .unwrap_or(0)
    }

    fn draw(&mut self, frame: &mut Frame) {
        let [scope_area, bar_area] =
            Layout::vertical([Constraint::Min(1), Constraint::Length(1)]).areas(frame.area());
        self.draw_scope(frame, scope_area);
        self.draw_bar(frame, bar_area);
    }

    fn draw_scope(&mut self, frame: &mut Frame, area: Rect) {
        let scope = self.engine.scope();
        let window = triggered_window(&scope, SCOPE_WINDOW);
        let peak = window.iter().fold(0.0f32, |m, s| m.max(s.abs()));
        let target = (peak * 1.2).max(0.15);
        self.scope_range += (target - self.scope_range) * 0.15;
        let range = self.scope_range as f64;
        let silent = peak < 0.001;

        // One point per braille dot column; more would only cost time
        let width = (area.width as usize * 2).max(2);
        let points: Vec<(f64, f64)> = (0..width)
            .map(|i| {
                let sample = window[i * (window.len() - 1) / (width - 1)];
                (i as f64 / (width - 1) as f64, sample as f64)
            })
            .collect();

        let canvas = Canvas::default()
            .marker(Marker::Braille)
            .x_bounds([0.0, 1.0])
            .y_bounds([-range, range])
            .paint(move |ctx| {
                if silent {
                    ctx.draw(&canvas::Line::new(0.0, 0.0, 1.0, 0.0, DIM));
                    return;
                }
                for pair in points.windows(2) {
                    let ((x1, y1), (x2, y2)) = (pair[0], pair[1]);
                    ctx.draw(&canvas::Line::new(x1, y1, x2, y2, ACCENT));
                }
            });
        frame.render_widget(canvas, area);
    }

    fn draw_bar(&mut self, frame: &mut Frame, area: Rect) {
        let config = self.engine.config();
        let settings = [
            ("lang", self.languages[self.language].to_string()),
            ("wave", config.waveform.to_string()),
            ("vol", format!("{:.0}%", config.volume * 100.0)),
        ];

        let mut left = vec![Span::styled(" codebeats ", Style::new().fg(ACCENT))];
        for (i, (label, value)) in settings.into_iter().enumerate() {
            let value_style = if i == self.selected {
                Style::new().add_modifier(Modifier::REVERSED)
            } else {
                Style::new()
            };
            left.push(Span::styled(format!("  {label} "), Style::new().fg(DIM)));
            left.push(Span::styled(format!(" {value} "), value_style));
        }

        if self
            .message
            .as_ref()
            .is_some_and(|(_, until)| Instant::now() >= *until)
        {
            self.message = None;
        }
        let right = match &self.message {
            Some((message, _)) => Span::styled(format!("{message} "), Style::new().fg(ACCENT)),
            None => Span::styled("←→ select  ↑↓ change  q quit ", Style::new().fg(DIM)),
        };

        frame.render_widget(Line::from(left), area);
        frame.render_widget(Line::from(right).alignment(Alignment::Right), area);
    }
}

/// The last `len` samples, shifted back to start on a rising zero crossing so periodic waves hold still
fn triggered_window(scope: &[f32], len: usize) -> &[f32] {
    let latest = scope.len() - len;
    let start = (1..=latest)
        .rev()
        .take(len)
        .find(|&i| scope[i - 1] < 0.0 && scope[i] >= 0.0)
        .unwrap_or(latest);
    &scope[start..start + len]
}

fn step(index: usize, delta: isize, len: usize) -> usize {
    (index as isize + delta).rem_euclid(len as isize) as usize
}
