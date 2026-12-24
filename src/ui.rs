use ratatui::layout::{Alignment, Constraint, Direction, Layout, Rect};
use ratatui::style::{Color, Modifier, Style};
use ratatui::text::{Line, Span};
use ratatui::widgets::{Block, Borders, Clear, Gauge, Paragraph, Wrap};
use ratatui::Frame;

use crate::app::{App, Modal, ToastKind};
use crate::fprintd::VerifyTarget;
use crate::model::{Finger, FingerSlot, Hand};

const MIN_WIDTH: u16 = 60;
const MIN_HEIGHT: u16 = 16;

pub fn render(frame: &mut Frame, app: &App) {
    let area = frame.area();
    if area.width < MIN_WIDTH || area.height < MIN_HEIGHT {
        render_too_small(frame, area);
        return;
    }

    let chunks = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Length(3), // header
            Constraint::Min(8),    // Left / Right hand panels
            Constraint::Length(if app.toast.is_some() { 3 } else { 0 }), // optional toast banner
            Constraint::Length(2), // keybind footer
        ])
        .split(area);

    render_header(frame, chunks[0], app);
    render_hands(frame, chunks[1], app);
    if app.toast.is_some() {
        render_toast(frame, chunks[2], app);
    }
    render_footer(frame, chunks[3]);

    if let Some(modal) = &app.modal {
        render_modal(frame, area, app, modal);
    }
}

fn render_too_small(frame: &mut Frame, area: Rect) {
    let msg = format!(
        "Terminal too small ({}x{}). Minimum required: {}x{}.",
        area.width, area.height, MIN_WIDTH, MIN_HEIGHT
    );
    let block = Block::default().borders(Borders::ALL).title("fprint-tui");
    let paragraph = Paragraph::new(msg)
        .block(block)
        .alignment(Alignment::Center)
        .wrap(Wrap { trim: true });
    frame.render_widget(paragraph, area);
}

fn render_header(frame: &mut Frame, area: Rect, app: &App) {
    let text = match &app.reader {
        Some(reader) => {
            let count = app.enrolled_count();
            Line::from(vec![
                Span::styled(
                    "fprint-tui",
                    Style::default()
                        .fg(Color::Cyan)
                        .add_modifier(Modifier::BOLD),
                ),
                Span::raw("  │  "),
                Span::styled(&reader.name, Style::default().add_modifier(Modifier::BOLD)),
                Span::raw(format!(" ({})  │  ", reader.scan_type.as_str())),
                Span::styled(
                    format!("{count} / 10 enrolled"),
                    Style::default().fg(if count > 0 {
                        Color::Green
                    } else {
                        Color::DarkGray
                    }),
                ),
            ])
        }
        None if app.loading => Line::from(vec![
            Span::styled(
                "fprint-tui",
                Style::default()
                    .fg(Color::Cyan)
                    .add_modifier(Modifier::BOLD),
            ),
            Span::raw("  │  Connecting to fprintd…"),
        ]),
        None => Line::from(vec![
            Span::styled(
                "fprint-tui",
                Style::default()
                    .fg(Color::Cyan)
                    .add_modifier(Modifier::BOLD),
            ),
            Span::raw("  │  "),
            Span::styled(
                "No reader connected (press R to retry)",
                Style::default().fg(Color::Red),
            ),
        ]),
    };

    let header = Paragraph::new(text)
        .block(Block::default().borders(Borders::ALL))
        .alignment(Alignment::Left);
    frame.render_widget(header, area);
}

fn render_hands(frame: &mut Frame, area: Rect, app: &App) {
    let cols = Layout::default()
        .direction(Direction::Horizontal)
        .constraints([Constraint::Percentage(50), Constraint::Percentage(50)])
        .split(area);

    render_hand_panel(frame, cols[0], app, Hand::Left, "Left Hand");
    render_hand_panel(frame, cols[1], app, Hand::Right, "Right Hand");
}

fn render_hand_panel(frame: &mut Frame, area: Rect, app: &App, hand: Hand, title: &str) {
    let fingers = [
        Finger::Thumb,
        Finger::Index,
        Finger::Middle,
        Finger::Ring,
        Finger::Little,
    ];

    let is_active_hand = app.selected.hand == hand;
    let border_style = if is_active_hand {
        Style::default().fg(Color::Cyan)
    } else {
        Style::default()
    };

    let mut lines = Vec::with_capacity(fingers.len());
    for finger in fingers {
        let slot = FingerSlot::new(hand, finger);
        let enrolled = app.is_enrolled(slot);
        let selected = app.selected == slot;

        let marker = if enrolled { "●" } else { "○" };
        let status_text = if enrolled { "enrolled" } else { "empty" };
        let short_name = match finger {
            Finger::Thumb => "Thumb ",
            Finger::Index => "Index ",
            Finger::Middle => "Middle",
            Finger::Ring => "Ring  ",
            Finger::Little => "Little",
        };

        let row_style = if selected {
            Style::default()
                .add_modifier(Modifier::REVERSED)
                .add_modifier(Modifier::BOLD)
        } else {
            Style::default()
        };

        let marker_style = if selected {
            row_style
        } else if enrolled {
            Style::default().fg(Color::Green)
        } else {
            Style::default().fg(Color::DarkGray)
        };

        let status_style = if selected {
            row_style
        } else if enrolled {
            Style::default().fg(Color::Green)
        } else {
            Style::default().fg(Color::DarkGray)
        };

        lines.push(Line::from(vec![
            Span::styled(if selected { " ▸ " } else { "   " }, row_style),
            Span::styled(format!("{marker} "), marker_style),
            Span::styled(format!("{short_name}  "), row_style),
            Span::styled(status_text, status_style),
            Span::styled(" ", row_style),
        ]));
    }

    let block = Block::default()
        .borders(Borders::ALL)
        .border_style(border_style)
        .title(title);
    let paragraph = Paragraph::new(lines).block(block);
    frame.render_widget(paragraph, area);
}

fn render_toast(frame: &mut Frame, area: Rect, app: &App) {
    let Some(toast) = &app.toast else {
        return;
    };
    let (prefix, color) = match toast.kind {
        ToastKind::Info => ("INFO", Color::Cyan),
        ToastKind::Success => ("OK", Color::Green),
        ToastKind::Error => ("ERROR", Color::Red),
    };
    let line = Line::from(vec![
        Span::styled(
            format!("{prefix}: "),
            Style::default().fg(color).add_modifier(Modifier::BOLD),
        ),
        Span::raw(&toast.message),
    ]);
    let block = Block::default()
        .borders(Borders::ALL)
        .border_style(Style::default().fg(color));
    let paragraph = Paragraph::new(line)
        .block(block)
        .wrap(Wrap { trim: true });
    frame.render_widget(paragraph, area);
}

fn render_footer(frame: &mut Frame, area: Rect) {
    let hints = Line::from(vec![
        Span::styled("←/→ h/l", Style::default().add_modifier(Modifier::BOLD)),
        Span::raw(" hand  "),
        Span::styled("↑/↓ j/k", Style::default().add_modifier(Modifier::BOLD)),
        Span::raw(" finger  "),
        Span::styled("Enter/e", Style::default().add_modifier(Modifier::BOLD)),
        Span::raw(" enroll  "),
        Span::styled("v/V", Style::default().add_modifier(Modifier::BOLD)),
        Span::raw(" verify/any  "),
        Span::styled("d/D", Style::default().add_modifier(Modifier::BOLD)),
        Span::raw(" delete/all  "),
        Span::styled("R", Style::default().add_modifier(Modifier::BOLD)),
        Span::raw(" refresh  "),
        Span::styled("q", Style::default().add_modifier(Modifier::BOLD)),
        Span::raw(" quit"),
    ]);
    let paragraph = Paragraph::new(hints)
        .alignment(Alignment::Center)
        .wrap(Wrap { trim: true });
    frame.render_widget(paragraph, area);
}

fn render_modal(frame: &mut Frame, area: Rect, app: &App, modal: &Modal) {
    let modal_area = centered_rect(70, 55, area);
    frame.render_widget(Clear, modal_area);

    match modal {
        Modal::Enroll {
            slot,
            completed_stages,
            total_stages,
            status,
            finished_error,
            finger_needed,
            finger_present,
        } => {
            let block = Block::default()
                .borders(Borders::ALL)
                .border_style(Style::default().fg(if *finished_error {
                    Color::Red
                } else {
                    Color::Cyan
                }))
                .title(format!(" Enroll: {} ", slot.label()));
            let inner = block.inner(modal_area);
            frame.render_widget(block, modal_area);

            let rows = Layout::default()
                .direction(Direction::Vertical)
                .constraints([
                    Constraint::Length(3), // gauge
                    Constraint::Length(2), // prompt / sensor state
                    Constraint::Min(2),    // status text
                    Constraint::Length(1), // hint
                ])
                .split(inner);

            let ratio = if *total_stages > 0 {
                (*completed_stages as f64 / *total_stages as f64).clamp(0.0, 1.0)
            } else {
                0.0
            };
            let gauge = Gauge::default()
                .block(Block::default().borders(Borders::ALL).title("Progress"))
                .gauge_style(Style::default().fg(if *finished_error {
                    Color::Red
                } else {
                    Color::Green
                }))
                .ratio(ratio)
                .label(format!("{completed_stages} / {total_stages} stages"));
            frame.render_widget(gauge, rows[0]);

            let prompt_text = match &app.reader {
                Some(r) => r.scan_type.prompt(),
                None => "Scan your finger",
            };
            let presence = presence_label(*finger_needed, *finger_present);
            let info = Paragraph::new(Line::from(vec![
                Span::raw(prompt_text),
                Span::raw("  •  "),
                Span::styled(presence, Style::default().fg(Color::Yellow)),
            ]))
            .alignment(Alignment::Center)
            .wrap(Wrap { trim: true });
            frame.render_widget(info, rows[1]);

            let status_p = Paragraph::new(status.as_str())
                .style(Style::default().fg(if *finished_error {
                    Color::Red
                } else {
                    Color::Reset
                }))
                .alignment(Alignment::Center)
                .wrap(Wrap { trim: true });
            frame.render_widget(status_p, rows[2]);

            let hint = if *finished_error {
                "Press any key to close"
            } else {
                "Press Esc to cancel"
            };
            frame.render_widget(
                Paragraph::new(hint)
                    .style(Style::default().fg(Color::DarkGray))
                    .alignment(Alignment::Center),
                rows[3],
            );
        }
        Modal::Verify {
            target,
            matched_slot,
            status,
            finished_error,
            finger_needed,
            finger_present,
        } => {
            let title = match target {
                VerifyTarget::Finger(slot) => format!(" Verify: {} ", slot.label()),
                VerifyTarget::Any => " Verify: Any Enrolled Finger ".to_string(),
            };
            let block = Block::default()
                .borders(Borders::ALL)
                .border_style(Style::default().fg(if *finished_error {
                    Color::Red
                } else {
                    Color::Cyan
                }))
                .title(title);
            let inner = block.inner(modal_area);
            frame.render_widget(block, modal_area);

            let rows = Layout::default()
                .direction(Direction::Vertical)
                .constraints([
                    Constraint::Length(2), // prompt / sensor state
                    Constraint::Length(2), // matched finger (verify-any)
                    Constraint::Min(2),    // status text
                    Constraint::Length(1), // hint
                ])
                .split(inner);

            let prompt_text = match &app.reader {
                Some(r) => r.scan_type.prompt(),
                None => "Scan your finger",
            };
            let presence = presence_label(*finger_needed, *finger_present);
            let info = Paragraph::new(Line::from(vec![
                Span::raw(prompt_text),
                Span::raw("  •  "),
                Span::styled(presence, Style::default().fg(Color::Yellow)),
            ]))
            .alignment(Alignment::Center)
            .wrap(Wrap { trim: true });
            frame.render_widget(info, rows[0]);

            let matched_line = match matched_slot {
                Some(slot) => format!("Matched finger: {}", slot.label()),
                None => String::new(),
            };
            frame.render_widget(
                Paragraph::new(matched_line)
                    .style(Style::default().fg(Color::Green))
                    .alignment(Alignment::Center),
                rows[1],
            );

            frame.render_widget(
                Paragraph::new(status.as_str())
                    .style(Style::default().fg(if *finished_error {
                        Color::Red
                    } else {
                        Color::Reset
                    }))
                    .alignment(Alignment::Center)
                    .wrap(Wrap { trim: true }),
                rows[2],
            );

            let hint = if *finished_error {
                "Press any key to close"
            } else {
                "Press Esc to cancel"
            };
            frame.render_widget(
                Paragraph::new(hint)
                    .style(Style::default().fg(Color::DarkGray))
                    .alignment(Alignment::Center),
                rows[3],
            );
        }
        Modal::Confirm {
            prompt,
            selected_yes,
            ..
        } => {
            let block = Block::default()
                .borders(Borders::ALL)
                .border_style(Style::default().fg(Color::Yellow))
                .title(" Confirm ");
            let inner = block.inner(modal_area);
            frame.render_widget(block, modal_area);

            let rows = Layout::default()
                .direction(Direction::Vertical)
                .constraints([
                    Constraint::Min(3),    // prompt
                    Constraint::Length(1), // buttons
                    Constraint::Length(1), // hint
                ])
                .split(inner);

            frame.render_widget(
                Paragraph::new(prompt.as_str())
                    .alignment(Alignment::Center)
                    .wrap(Wrap { trim: true }),
                rows[0],
            );

            let no_style = if !*selected_yes {
                Style::default()
                    .add_modifier(Modifier::REVERSED)
                    .add_modifier(Modifier::BOLD)
            } else {
                Style::default()
            };
            let yes_style = if *selected_yes {
                Style::default()
                    .fg(Color::Red)
                    .add_modifier(Modifier::REVERSED)
                    .add_modifier(Modifier::BOLD)
            } else {
                Style::default().fg(Color::Red)
            };

            let buttons = Line::from(vec![
                Span::styled(" [ No / Cancel ] ", no_style),
                Span::raw("   "),
                Span::styled(" [ Yes ] ", yes_style),
            ]);
            frame.render_widget(Paragraph::new(buttons).alignment(Alignment::Center), rows[1]);

            frame.render_widget(
                Paragraph::new("←/→ or Tab to choose, Enter to confirm, y/n, Esc to cancel")
                    .style(Style::default().fg(Color::DarkGray))
                    .alignment(Alignment::Center),
                rows[2],
            );
        }
    }
}

fn presence_label(finger_needed: bool, finger_present: bool) -> &'static str {
    if finger_present {
        "Finger detected"
    } else if finger_needed {
        "Waiting for finger"
    } else {
        "Lift finger / preparing"
    }
}

fn centered_rect(percent_x: u16, percent_y: u16, area: Rect) -> Rect {
    let vertical = Layout::default()
        .direction(Direction::Vertical)
        .constraints([
            Constraint::Percentage((100 - percent_y) / 2),
            Constraint::Percentage(percent_y),
            Constraint::Percentage((100 - percent_y) / 2),
        ])
        .split(area);

    Layout::default()
        .direction(Direction::Horizontal)
        .constraints([
            Constraint::Percentage((100 - percent_x) / 2),
            Constraint::Percentage(percent_x),
            Constraint::Percentage((100 - percent_x) / 2),
        ])
        .split(vertical[1])[1]
}
