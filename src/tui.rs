//! Terminal UI: oscilloscope, lit piano keys, and live language / waveform / volume controls.

use codebeats::{CodeBeatsEngine, NoteEvent, Waveform, embedded_configs, waveforms};
use ratatui::buffer::Buffer;
use ratatui::crossterm::event::{self, Event, KeyCode, KeyEvent, KeyEventKind, KeyModifiers};
use ratatui::layout::{Alignment, Constraint, Layout, Rect};
use ratatui::style::{Color, Style};
use ratatui::symbols::Marker;
use ratatui::text::{Line, Span};
use ratatui::widgets::canvas::{self, Canvas};
use ratatui::widgets::{Block, BorderType, Borders, Clear, Paragraph};
use ratatui::{DefaultTerminal, Frame};
use std::io;
use std::time::{Duration, Instant};

const FRAME_TIME: Duration = Duration::from_millis(16);
const EASTER_EGG_TIME: Duration = Duration::from_secs(3);
/// Samples shown in the oscilloscope, about 25 ms at 48 kHz
const SCOPE_WINDOW: usize = 1200;
/// Piano range A1–B5 (MIDI numbers), which covers every note in the configs
const PIANO_LOW: i32 = 33;
const PIANO_HIGH: i32 = 83;

const SETTINGS: [&str; 3] = ["LANGUAGE", "WAVEFORM", "VOLUME"];
const DIM: Color = Color::Rgb(90, 90, 120);

struct App {
    engine: CodeBeatsEngine,
    languages: Vec<&'static str>,
    language: usize,
    waveforms: Vec<(Waveform, &'static str)>,
    selected: usize,
    /// Smoothed vertical range of the oscilloscope, so quiet notes stay visible
    scope_range: f32,
    easter_egg_until: Option<Instant>,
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
        scope_range: 0.2,
        easter_egg_until: None,
        error: None,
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
                    self.easter_egg_until = Some(Instant::now() + EASTER_EGG_TIME);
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

    /// Returns false when the user quits
    fn handle_key(&mut self, key: KeyEvent) -> bool {
        match key.code {
            KeyCode::Char('q') | KeyCode::Esc => return false,
            KeyCode::Char('c') if key.modifiers.contains(KeyModifiers::CONTROL) => return false,
            KeyCode::Left | KeyCode::Char('h') => {
                self.selected = step(self.selected, -1, SETTINGS.len())
            }
            KeyCode::Right | KeyCode::Char('l') | KeyCode::Tab => {
                self.selected = step(self.selected, 1, SETTINGS.len())
            }
            KeyCode::Up | KeyCode::Char('k') => self.change(1),
            KeyCode::Down | KeyCode::Char('j') => self.change(-1),
            _ => {}
        }
        true
    }

    /// Up (+1) moves to the previous list entry or raises the volume
    fn change(&mut self, delta: isize) {
        self.error = None;
        match self.selected {
            0 => {
                self.language = step(self.language, -delta, self.languages.len());
                match embedded_configs::load_config(self.languages[self.language]) {
                    Ok(config) => self.engine.set_keyboard_config(config),
                    Err(e) => self.error = Some(e.to_string()),
                }
            }
            1 => {
                let next = step(self.waveform_index(), -delta, self.waveforms.len());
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

    fn draw(&mut self, frame: &mut Frame) {
        let [scope_area, piano_area, settings_area, help_area] = Layout::vertical([
            Constraint::Min(6),
            Constraint::Length(4),
            Constraint::Length(3),
            Constraint::Length(1),
        ])
        .areas(frame.area());

        let visuals = self.engine.visuals();
        self.draw_scope(frame, scope_area, &visuals.scope);
        draw_piano(frame.buffer_mut(), piano_area, &visuals.notes);
        self.draw_settings(frame, settings_area);

        let help = match &self.error {
            Some(error) => Line::styled(format!(" ✗ {error}"), Style::new().fg(Color::Red)),
            None => Line::styled(
                " ←→ select   ↑↓ change   q quit      keep typing anywhere, every key plays",
                Style::new().fg(DIM),
            ),
        };
        frame.render_widget(help, help_area);

        if self
            .easter_egg_until
            .is_some_and(|until| Instant::now() < until)
        {
            draw_easter_egg(frame, scope_area);
        }
    }

    fn draw_scope(&mut self, frame: &mut Frame, area: Rect, scope: &[f32]) {
        let window = triggered_window(scope, SCOPE_WINDOW);
        let peak = window.iter().fold(0.0f32, |m, s| m.max(s.abs()));
        let target = (peak * 1.2).max(0.15);
        self.scope_range += (target - self.scope_range) * 0.15;
        let range = self.scope_range as f64;
        let silent = peak < 0.001;

        let block = Block::bordered()
            .border_type(BorderType::Rounded)
            .border_style(Style::new().fg(DIM))
            .title(Line::from(gradient_spans(" ♪ C O D E B E A T S ")))
            .title(
                Line::styled(
                    format!(" {} ", self.engine.config().waveform),
                    Style::new().fg(gradient(1.0)),
                )
                .alignment(Alignment::Right),
            );

        // One point per braille dot column; more would only cost time
        let width = (area.width.saturating_sub(2) as usize * 2).max(2);
        let points: Vec<(f64, f64)> = (0..width)
            .map(|i| {
                let sample = window[i * (window.len() - 1) / (width - 1)];
                (i as f64 / (width - 1) as f64, sample as f64)
            })
            .collect();

        let canvas = Canvas::default()
            .block(block)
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
                    ctx.draw(&canvas::Line::new(x1, y1, x2, y2, gradient(x1 as f32)));
                }
            });
        frame.render_widget(canvas, area);
    }

    fn draw_settings(&self, frame: &mut Frame, area: Rect) {
        let config = self.engine.config();
        let filled = (config.volume * 10.0).round() as usize;
        let values = [
            self.languages[self.language].to_string(),
            config.waveform.to_string(),
            format!(
                "{}{} {:>3.0}%",
                "▰".repeat(filled),
                "▱".repeat(10 - filled),
                config.volume * 100.0
            ),
        ];

        let mut spans = vec![Span::raw(" ")];
        for (i, (label, value)) in SETTINGS.iter().zip(values).enumerate() {
            let selected = i == self.selected;
            let (label_style, value_style, arrows) = if selected {
                (
                    Style::new()
                        .fg(Color::Black)
                        .bg(gradient(i as f32 / 2.0))
                        .bold(),
                    Style::new().fg(Color::White).bold(),
                    ("‹", "›"),
                )
            } else {
                (
                    Style::new().fg(DIM),
                    Style::new().fg(Color::Gray),
                    (" ", " "),
                )
            };
            spans.push(Span::styled(format!(" {label} "), label_style));
            spans.push(Span::styled(
                format!(" {} {value} {} ", arrows.0, arrows.1),
                value_style,
            ));
            spans.push(Span::raw("  "));
        }

        let description = match self.selected {
            0 => config.keyboard_config.description.clone(),
            1 => self.waveforms[self.waveform_index()].1.to_string(),
            _ => "Applies to the next notes you play".to_string(),
        };
        let lines = vec![
            Line::from(spans),
            Line::styled(format!(" {description}"), Style::new().fg(DIM).italic()),
        ];
        let block = Block::new()
            .borders(Borders::TOP)
            .border_style(Style::new().fg(DIM));
        frame.render_widget(Paragraph::new(lines).block(block), area);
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

fn draw_piano(buf: &mut Buffer, area: Rect, notes: &[(f32, f32)]) {
    let whites: Vec<i32> = (PIANO_LOW..=PIANO_HIGH).filter(|&m| !is_black(m)).collect();
    if (area.width as usize) < whites.len() || area.height < 2 {
        return;
    }

    let mut levels = [0.0f32; (PIANO_HIGH - PIANO_LOW + 1) as usize];
    for &(frequency, level) in notes {
        let midi = (69.0 + 12.0 * (frequency / 440.0).log2()).round() as i32;
        if (PIANO_LOW..=PIANO_HIGH).contains(&midi) {
            let slot = &mut levels[(midi - PIANO_LOW) as usize];
            *slot = slot.max(level);
        }
    }
    let level_of = |midi: i32| levels[(midi - PIANO_LOW) as usize];

    let key_width = area.width as usize / whites.len();
    let offset = area.x + (area.width - (key_width * whites.len()) as u16) / 2;
    let key_rows = area.height - 1;

    for (i, &white) in whites.iter().enumerate() {
        for dx in 0..key_width {
            let x = offset + (i * key_width + dx) as u16;
            // Black keys straddle the boundary between two white keys
            let black = if dx + 1 == key_width && white < PIANO_HIGH && is_black(white + 1) {
                Some(white + 1)
            } else if dx == 0 && key_width > 2 && is_black(white - 1) && white > PIANO_LOW {
                Some(white - 1)
            } else {
                None
            };

            for row in 0..key_rows {
                let cell = &mut buf[(x, area.y + row)];
                match black {
                    Some(b) if row + 1 < key_rows => {
                        let color = blend(Color::Rgb(25, 25, 35), pitch_color(b), level_of(b));
                        cell.set_symbol(" ").set_bg(color);
                    }
                    _ => {
                        let color = blend(
                            Color::Rgb(205, 205, 220),
                            pitch_color(white),
                            level_of(white),
                        );
                        let symbol = if dx + 1 == key_width { "▕" } else { " " };
                        cell.set_symbol(symbol)
                            .set_fg(Color::Rgb(110, 110, 135))
                            .set_bg(color);
                    }
                }
            }
        }

        if white % 12 == 0 {
            let x = offset + (i * key_width) as u16;
            let label = format!("C{}", white / 12 - 1);
            buf.set_string(x, area.y + key_rows, label, Style::new().fg(DIM));
        }
    }
}

fn draw_easter_egg(frame: &mut Frame, area: Rect) {
    let width = 44.min(area.width);
    let banner = Rect::new(
        area.x + (area.width - width) / 2,
        area.y + (area.height / 2).saturating_sub(1),
        width,
        3.min(area.height),
    );
    frame.render_widget(Clear, banner);
    frame.render_widget(
        Paragraph::new(Line::styled(
            "💨  おっぽこ こっぽこ すってんてん!  💨",
            Style::new().fg(Color::Black).bold(),
        ))
        .alignment(Alignment::Center)
        .block(Block::bordered().border_type(BorderType::Double))
        .style(Style::new().bg(gradient(0.5))),
        banner,
    );
}

fn is_black(midi: i32) -> bool {
    matches!(midi % 12, 1 | 3 | 6 | 8 | 10)
}

fn pitch_color(midi: i32) -> Color {
    gradient((midi - PIANO_LOW) as f32 / (PIANO_HIGH - PIANO_LOW) as f32)
}

/// Cyan → violet → pink as t goes from 0 to 1
fn gradient(t: f32) -> Color {
    const CYAN: (f32, f32, f32) = (0.0, 229.0, 255.0);
    const VIOLET: (f32, f32, f32) = (150.0, 90.0, 255.0);
    const PINK: (f32, f32, f32) = (255.0, 60.0, 170.0);
    let t = t.clamp(0.0, 1.0) * 2.0;
    let (a, b, f) = if t <= 1.0 {
        (CYAN, VIOLET, t)
    } else {
        (VIOLET, PINK, t - 1.0)
    };
    let mix = |x: f32, y: f32| (x + (y - x) * f) as u8;
    Color::Rgb(mix(a.0, b.0), mix(a.1, b.1), mix(a.2, b.2))
}

fn gradient_spans(text: &str) -> Vec<Span<'_>> {
    let last = (text.chars().count() - 1).max(1) as f32;
    text.char_indices()
        .enumerate()
        .map(|(i, (byte, c))| {
            Span::styled(
                &text[byte..byte + c.len_utf8()],
                Style::new().fg(gradient(i as f32 / last)).bold(),
            )
        })
        .collect()
}

fn blend(base: Color, lit: Color, level: f32) -> Color {
    match (base, lit) {
        (Color::Rgb(r1, g1, b1), Color::Rgb(r2, g2, b2)) => {
            let level = level.clamp(0.0, 1.0);
            let mix = |a: u8, b: u8| (a as f32 + (b as f32 - a as f32) * level) as u8;
            Color::Rgb(mix(r1, r2), mix(g1, g2), mix(b1, b2))
        }
        _ => base,
    }
}

fn step(index: usize, delta: isize, len: usize) -> usize {
    (index as isize + delta).rem_euclid(len as isize) as usize
}
