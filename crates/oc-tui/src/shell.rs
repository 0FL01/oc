//! Upstream v2.0.12 shell: root regions, session area, prompt box, status
//! row, prompt footer and devtools bar.
//!
//! Geometry uses actual frame dimensions and bounded transcript rows. Safe DTOs
//! supply the title, Location, parent relationship, model/agent and measured usage.
//! Native debug chrome appears only for explicit `debug.devtools: true` (D29) and labels the in-process runtime: upstream
//! server/Theme/Tools/Experiments actions are not advertised as working controls.
//!
//! Transient notes render as the upstream toast (`ui/toast.tsx:48-50`). Shared
//! modal dialogs composite last, without reserving any transcript/prompt rows.
//! Composition and golden-frame regressions live in `shell/tests.rs`.

use oc_core::queries::{McpStatus, TabIndicators};
use ratatui::{
    Frame,
    layout::{Alignment, Rect},
    style::{Color, Modifier, Style},
    symbols::border,
    text::{Line, Span},
    widgets::{
        Block, Borders, Clear, Padding, Paragraph, Scrollbar, ScrollbarOrientation, ScrollbarState,
    },
};
use unicode_segmentation::UnicodeSegmentation;
use unicode_width::UnicodeWidthStr;

use crate::app::{
    NoteVariant, TAB_SPINNER_FRAMES, TabAttention, TabPulseFrame, TabUnread, TuiState, TuiStatus,
    tab_glow_intensity,
};
use crate::layout;
use crate::theme::{Theme, tint};

/// Prompt left border: upstream `SplitBorder` vertical `┃`
/// (`component/prompt/index.tsx:1653-1656`).
const PROMPT_BORDER: border::Set<'static> = border::Set {
    vertical_left: "┃",
    ..border::PLAIN
};

/// Upstream fallback when a session has no title (`component/session-tabs.tsx:1561`).
pub const UNTITLED_SESSION: &str = "Untitled session";
/// Promoted sessionless Home slot (`context/session-tabs-model.ts:8`).
pub(crate) const NEW_SESSION_TAB_TITLE: &str = "New session";
/// Jump-to-bottom affordance (`routes/session/index.tsx:1346`).
pub const JUMP_TO_LATEST: &str = "Jump to latest ↓";
/// Interrupt hint while a turn streams (`component/prompt/index.tsx:139-142`).
pub const ESC_INTERRUPT: (&str, &str) = ("esc ", "interrupt");
/// Prompt footer shortcuts (`feature-plugins/prompt/footer.tsx:89-104`).
pub const AGENTS_HINT: (&str, &str) = ("tab", "agents");
/// Prompt footer shortcuts (`feature-plugins/prompt/footer.tsx:89-104`).
pub const COMMANDS_HINT: (&str, &str) = (crate::commands::COMMANDS_BINDING, "commands");
/// Toast max width (`ui/toast.tsx:50`: `min(60, width - 6)`).
pub const TOAST_MAX_WIDTH: u16 = 60;
/// Toast right margin (`ui/toast.tsx:49`: `right={2}`).
pub const TOAST_RIGHT_MARGIN: u16 = 2;
/// End-of-title fade in upstream `component/session-tabs.tsx` (resting marquee).
const TAB_TITLE_FADE_WIDTH: usize = 4;

/// Safe startup capability states. Never carry raw configuration/provider errors.
#[derive(Debug, Clone, PartialEq, Eq)]
pub enum StartupFailure {
    /// Native application preflight stage/category (no raw error text).
    Preflight(oc_adapters::application::SpawnFailure),
    /// Actual native preflight, sharing the common safe cause projection.
    Diagnostic(oc_adapters::application::SpawnDiagnostic),
    /// The native application's session/history/catalog query failed.
    Query,
    QueryDiagnostic(oc_core::queries::ServiceDiagnostic),
}

/// Distinct native error route; shared native attachment never opens a second Db.
pub fn render_startup_failure(frame: &mut Frame<'_>, failure: StartupFailure) {
    let theme = Theme::dark();
    let area = frame.area();
    frame.render_widget(
        Block::default().style(Style::default().bg(theme.background())),
        area,
    );
    let diagnostic = match &failure {
        StartupFailure::Diagnostic(issue) => Some(issue.diagnostic.clone()),
        StartupFailure::QueryDiagnostic(diagnostic) => Some(diagnostic.clone()),
        _ => None,
    };
    let category = match failure {
        StartupFailure::Diagnostic(issue) => StartupFailure::Preflight(issue.category),
        StartupFailure::QueryDiagnostic(_) => StartupFailure::Query,
        other => other,
    };
    let (reason, action) = match category {
        StartupFailure::Preflight(category) => match category {
            oc_adapters::application::SpawnFailure::Configuration => (
                "Configuration load failed",
                "Check opencode.json/jsonc, cli.json/jsonc and selected model, then restart.",
            ),
            oc_adapters::application::SpawnFailure::MissingCredential => (
                "Selected provider credential missing",
                "Set a nonempty API key; if configured via {env:...}, export that variable in the launching shell.",
            ),
            oc_adapters::application::SpawnFailure::DiscoveryUnauthorized => (
                "Model discovery authentication rejected (401)",
                "Check the configured credential and catalog route; this does not test Responses access.",
            ),
            oc_adapters::application::SpawnFailure::DiscoveryForbidden => (
                "Model discovery access forbidden (403)",
                "Check catalog-listing permission or proxy policy; this does not test Responses access.",
            ),
            oc_adapters::application::SpawnFailure::DiscoveryHttp => (
                "Model discovery HTTP failure",
                "Check the configured catalog endpoint and provider service, then retry.",
            ),
            oc_adapters::application::SpawnFailure::DiscoveryNetwork => (
                "Model discovery network failure",
                "Check connectivity to the catalog endpoint and retry after the timeout.",
            ),
            oc_adapters::application::SpawnFailure::DiscoveryInvalidResponse => (
                "Model discovery invalid or empty catalog",
                "Check the provider's catalog response format and available models, then retry.",
            ),
            oc_adapters::application::SpawnFailure::DiscoveryInvalidConfig => (
                "Model discovery configuration invalid",
                "Check the configured provider URL, credential and headers, then retry.",
            ),
            oc_adapters::application::SpawnFailure::DiscoveryCancelled => (
                "Model discovery cancelled",
                "Retry catalog loading before selecting a model.",
            ),
            oc_adapters::application::SpawnFailure::SelectedModelAbsent => (
                "Selected model absent from catalog",
                "Discovery succeeded. Choose a model returned for this key or update the selected model.",
            ),
            oc_adapters::application::SpawnFailure::DataRootBusy => (
                "Data root busy",
                "Close the other oc process using this data directory, then retry.",
            ),
            oc_adapters::application::SpawnFailure::UnsafeDataRoot => (
                "Unsafe data root",
                "Choose a private, owned data directory without symlinks, then retry.",
            ),
            oc_adapters::application::SpawnFailure::DataRootUnavailable => (
                "Data root unavailable",
                "Check data-directory access and the --data-dir setting, then retry.",
            ),
            oc_adapters::application::SpawnFailure::Storage => (
                "Storage or saved selection failed",
                "Check the data directory and saved model selection, then retry.",
            ),
            oc_adapters::application::SpawnFailure::Recovery => (
                "Storage recovery failed",
                "Check data-directory access and available disk space, then retry.",
            ),
            oc_adapters::application::SpawnFailure::Runtime => (
                "Native runtime initialization failed",
                "Check the configured Location and native runtime settings, then retry.",
            ),
        },
        StartupFailure::Query => (
            "Session / catalog query failed",
            "Check the session's Location and data-directory access, then restart.",
        ),
        StartupFailure::Diagnostic(_) | StartupFailure::QueryDiagnostic(_) => {
            unreachable!("diagnostic category projected above")
        }
    };
    let unknown = diagnostic.as_ref().is_some_and(|diagnostic| {
        diagnostic.code == oc_core::queries::ServiceCode::UnknownConfigKey
    });
    let (reason, action) = if unknown {
        (
            "Config keys outside the OpenCode 2 schema",
            "Remove or rename each key below (OpenCode 2 schema only), then restart.",
        )
    } else {
        (reason, action)
    };
    let mut text = vec![
        Line::from("Native startup error").style(Style::default().add_modifier(Modifier::BOLD)),
        Line::from(""),
        Line::from(reason),
        Line::from(action),
        Line::from(""),
        Line::from(
            "Native owner uses a private same-user socket; a second database owner is refused.",
        ),
        Line::from("Older in-process oc2 instances must be closed normally before attaching."),
        Line::from("Raw configuration and provider details are not displayed."),
        Line::from(""),
        Line::from("esc / q / ctrl+c  exit"),
    ];
    if let Some(diagnostic) = diagnostic {
        text.insert(
            4,
            Line::from(format!(
                "Stage: {}; code: {}",
                diagnostic.stage.as_str(),
                diagnostic.code.as_str()
            )),
        );
        text.insert(5, Line::from(format!("Source: {}", diagnostic.source)));
        text.insert(
            6,
            Line::from(format!("Field: {}", diagnostic.field.join("."))),
        );
        // Detail lines (bounded, schema-only) each get their own row.
        for (offset, line) in diagnostic.to_string().lines().enumerate() {
            text.insert(7 + offset, Line::from(line.to_string()));
        }
    }
    frame.render_widget(
        Paragraph::new(text)
            .style(Style::default().fg(theme.text()).bg(theme.background()))
            .wrap(ratatui::widgets::Wrap { trim: false }),
        area.inner(ratatui::layout::Margin::new(2, 2)),
    );
}

/// Establish the truecolor base canvas before drawing any session contents.
pub fn render_background(frame: &mut Frame<'_>) {
    let area = frame.area();
    frame.render_widget(Block::default().style(background_style()), area);
}

/// Upstream paints the whole frame with `background.base` (`app.tsx:1310-1314`).
/// Its blank canvas cells carry truecolor white, not the terminal's default
/// foreground (which resolves differently under the shared PTY profile).
fn background_style() -> Style {
    Style::default()
        .fg(ratatui::style::Color::Rgb(255, 255, 255))
        .bg(Theme::dark().background())
}

fn region_cells(buffer: &ratatui::buffer::Buffer, region: Rect) -> Vec<ratatui::buffer::Cell> {
    let region = region.intersection(buffer.area);
    region.positions().map(|at| buffer[at].clone()).collect()
}

/// Render one whole frame: root background, tab strip, session area,
/// devtools bar, then the toast overlay.
pub fn render(frame: &mut Frame<'_>, state: &TuiState) {
    render_at(frame, state, std::time::Instant::now());
}

/// `render` with the tab clock at `now`. Records the painted tab strip and
/// whether any later layer covered it (see `render_tab_strip_only`).
pub fn render_at(frame: &mut Frame<'_>, state: &TuiState, now: std::time::Instant) {
    state.clear_prompt_paint();
    state.clear_sidebar_paint();
    state.clear_text_paint(frame.area());
    state.shells.footer_hit.set(None);
    let theme = Theme::dark();
    let area = frame.area();
    render_background(frame);
    let regions = shell_regions(state, area);
    state.prepare_tabs(area, now);
    let strip = tab_strip(state, area).map(|strip| {
        render_deck_tabs(frame, state, theme, regions.tabs, &strip);
        (regions.tabs, region_cells(frame.buffer_mut(), regions.tabs))
    });
    *state.tab_strip_paint.borrow_mut() = strip;
    let (route, terminal_pane) = crate::terminal_view::split(state, regions.session);
    let main = session_main(state, route);
    if let Some(sidebar) = sidebar_layout(state, area) {
        render_sidebar(frame, state, theme, &sidebar);
    }
    render_session(frame, state, theme, main);
    crate::approval_view::render(frame, state, main);
    crate::question_view::render(frame, state, main);
    crate::composer::render(frame, state, main, theme);
    crate::terminal_view::render_pane(frame, state, terminal_pane, theme);
    render_devtools(frame, theme, regions.devtools);
    render_toast(frame, state, theme, area);
    crate::shell_jobs_view::render(frame, state, area);
    crate::dialog::render(frame, state);
    state.tab_strip_clean.set(
        state
            .tab_strip_paint
            .borrow()
            .as_ref()
            .is_some_and(|(region, cells)| region_cells(frame.buffer_mut(), *region) == *cells),
    );
}

/// The region the tab strip was last painted in.
pub fn tab_strip_region(state: &TuiState) -> Option<Rect> {
    state
        .tab_strip_paint
        .borrow()
        .as_ref()
        .map(|(region, _)| *region)
}

/// Repaint only the tab strip into `frame`: valid when nothing but the strip
/// changed since the last full frame, the strip keeps its region and no
/// later layer covered it. The strip's cells equal `render_at`'s, and no
/// cell outside the region is written.
pub fn render_tab_strip_only(
    frame: &mut Frame<'_>,
    state: &TuiState,
    now: std::time::Instant,
) -> bool {
    if !state.tab_strip_clean.get() {
        return false;
    }
    let area = frame.area();
    let regions = shell_regions(state, area);
    if state
        .tab_strip_paint
        .borrow()
        .as_ref()
        .map(|(region, _)| *region)
        != Some(regions.tabs)
    {
        return false;
    }
    state.prepare_tabs(area, now);
    let Some(strip) = tab_strip(state, area) else {
        return false;
    };
    let buffer = frame.buffer_mut();
    for at in regions.tabs.intersection(buffer.area).positions() {
        buffer[at] = ratatui::buffer::Cell::default();
    }
    frame.render_widget(Block::default().style(background_style()), regions.tabs);
    render_deck_tabs(frame, state, Theme::dark(), regions.tabs, &strip);
    *state.tab_strip_paint.borrow_mut() =
        Some((regions.tabs, region_cells(frame.buffer_mut(), regions.tabs)));
    true
}

/// The same Home row allocation is used by drawing and tab hit-testing.
fn shell_regions(state: &TuiState, area: Rect) -> layout::ShellRegions {
    let mut regions = layout::configured_shell_regions(
        area,
        state.chrome.devtools_visible(),
        state.tab_rail_width(),
    );
    if state.home && state.tab_presentation().0.is_empty() {
        regions.session = Rect {
            height: area.height.saturating_sub(regions.devtools.height),
            ..area
        };
    }
    regions
}

/// Shared painted rectangles for the strip and nonmodal mouse routing.
pub fn tab_strip(state: &TuiState, area: Rect) -> Option<layout::HorizontalTabStrip> {
    let mut strip = tab_strip_layout(state, area)?;
    state.preview_tab_strip(&mut strip);
    Some(strip)
}

fn tab_strip_layout(state: &TuiState, area: Rect) -> Option<layout::HorizontalTabStrip> {
    let (tabs, active, can_add) = state.tab_presentation();
    if state.home && tabs.is_empty() {
        return None;
    }
    if let Some(hold) = &state.close_hold
        && hold.area == area
        && hold.until > std::time::Instant::now()
    {
        return Some(hold.strip.clone());
    }
    let region = shell_regions(state, area).tabs;
    if region.width == 0 || region.height == 0 {
        return None;
    }
    if layout::vertical_tabs_width(area.width, state.tab_rail_width()) > 0 {
        return Some(layout::vertical_tab_strip(
            region,
            if tabs.is_empty() {
                1
            } else {
                tabs.len() + usize::from(state.home)
            },
            state.tab_scroll.get(),
            !tabs.is_empty() && !state.home && can_add,
        ));
    }
    Some(layout::horizontal_tab_strip(
        region,
        if tabs.is_empty() {
            1
        } else {
            tabs.len() + usize::from(state.home)
        },
        Some(if state.home {
            tabs.len()
        } else if tabs.is_empty() {
            0
        } else {
            active
        }),
        0,
        !tabs.is_empty() && !state.home && can_add,
    ))
}

pub(crate) fn tab_region(state: &TuiState, area: Rect) -> Rect {
    shell_regions(state, area).tabs
}

fn session_main(state: &TuiState, area: Rect) -> Rect {
    let sidebar = !state.home
        && state.parent_id.is_none()
        && !state.chrome.sidebar_hidden
        && layout::sidebar_auto(area.width);
    Rect {
        width: area.width.saturating_sub(if sidebar {
            layout::SESSION_SIDEBAR_WIDTH
        } else {
            0
        }),
        ..area
    }
}

pub(crate) fn prompt_main(state: &TuiState, frame: Rect) -> Rect {
    session_main(
        state,
        crate::terminal_view::split(state, shell_regions(state, frame).session).0,
    )
}

fn session_regions(state: &TuiState, area: Rect, terminal_height: u16) -> layout::SessionRegions {
    if state.approvals.active().is_some() {
        let mut regions = layout::dynamic_session_regions(area, 0, 0);
        regions.transcript.height =
            regions
                .content
                .height
                .saturating_sub(crate::approval_view::inline_height(
                    state,
                    regions.content.width,
                    state.detail_area().width,
                ));
        return regions;
    }
    let input = prompt_lines(state, area.width);
    let jobs_height = crate::composer::height(state);
    if jobs_height > 0 {
        let mut regions = layout::dynamic_session_regions(area, 0, 0);
        regions.transcript.height = regions.content.height.saturating_sub(jobs_height);
        return regions;
    }
    if state.questions.active().is_some() {
        let mut regions = layout::dynamic_session_regions(area, 0, 0);
        let form_height = crate::question_view::height(state, area.width, terminal_height)
            .min(regions.content.height);
        // The status box remains a height-1 flex sibling before FormPrompt,
        // even without a visible action (index.tsx:1331-1387). It is not an
        // extra transcript row; the existing sticky slice must exclude it.
        let available = regions.content.height.saturating_sub(form_height);
        let status_height = available.min(layout::STATUS_ROW_HEIGHT);
        regions.transcript.height = available.saturating_sub(status_height);
        regions.status = Rect::new(
            regions.content.x,
            regions.transcript.bottom(),
            regions.content.width,
            status_height,
        );
        return regions;
    }
    let input_height = (input.len() as u16)
        .min((terminal_height / 3).max(6))
        .max(1);
    layout::dynamic_session_regions(area, 0, input_height + 3)
}

/// Exactly the rectangle used by `render_transcript`, including rail, sidebar,
/// prompt-height and content padding at this frame size.
pub(crate) fn transcript_area(state: &TuiState, area: Rect) -> Rect {
    if state.home {
        return Rect::default();
    }
    let shell = shell_regions(state, area);
    session_regions(
        state,
        session_main(state, crate::terminal_view::split(state, shell.session).0),
        area.height,
    )
    .transcript
}

/// Single active tab in the horizontal strip
/// (`component/session-tabs.tsx:1506-1508`, `context/session-tabs-model.ts:33-35`).
#[cfg(test)]
fn tab_line(
    theme: &Theme,
    tab_width: u16,
    title: Option<&str>,
    indicators: TabIndicators,
    busy: bool,
) -> Line<'static> {
    deck_tab_line(
        theme,
        tab_width,
        title,
        indicators,
        busy,
        0,
        true,
        false,
        false,
        (false, false),
        None,
        (0, 0.0, 0),
        TabPulseFrame::default(),
        false,
        false,
        2,
    )
}

#[allow(clippy::too_many_arguments)]
fn deck_tab_line(
    theme: &Theme,
    tab_width: u16,
    title: Option<&str>,
    indicators: TabIndicators,
    busy: bool,
    index: usize,
    selected: bool,
    home_slot: bool,
    hovered: bool,
    close: (bool, bool),
    attention: Option<TabAttention>,
    animation: (usize, f32, usize),
    pulse: TabPulseFrame,
    vertical: bool,
    compact: bool,
    number_width: usize,
) -> Line<'static> {
    let title = if home_slot {
        NEW_SESSION_TAB_TITLE
    } else {
        title.unwrap_or(UNTITLED_SESSION)
    };
    let tab_bg = tab_background(theme, selected, hovered, vertical, compact);
    let title_width =
        layout::tab_title_width(tab_width, number_width, vertical, compact, hovered).unwrap_or(0);
    let foreground = if hovered || selected {
        theme.text()
    } else {
        theme.text_muted()
    };
    let feedback = if attention.is_none() && pulse.unread == Some(TabUnread::Error) {
        theme.error()
    } else {
        theme.hue("accent", 200).unwrap_or(theme.primary())
    };
    let overflow = UnicodeWidthStr::width(title) > title_width;
    let visible = marquee_parts(title, title_width, animation.0);
    let used = visible
        .iter()
        .map(|(value, _)| UnicodeWidthStr::width(*value))
        .sum::<usize>();
    // Indicator cell: `numberWidth + 1` with the label right-aligned and one
    // padding cell (`component/session-tabs.tsx:1671-1682`). Status has no
    // idle label; a busy tab uses the first dot-spinner frame even without
    // animations (`TabIndicator`, `spinner-frames.ts`).
    let number = if attention.is_some() {
        theme.hue("accent", 200).unwrap_or(theme.primary())
    } else if busy {
        theme.hue("interactive", 200).unwrap_or(theme.primary())
    } else if pulse.unread.is_some() {
        feedback
    } else if hovered && !selected {
        foreground
    } else if selected {
        tint(theme.text(), tab_bg, 0.25)
    } else {
        tint(
            theme
                .color("text.formfield.base")
                .unwrap_or(theme.text_muted()),
            if vertical {
                theme.background_panel()
            } else {
                theme.background()
            },
            0.55,
        )
    };
    let number = if attention.is_none() && !busy {
        tint(
            number,
            feedback,
            if vertical {
                pulse.number_glow
            } else {
                f32::from(u8::from(pulse.complete))
            },
        )
    } else {
        number
    };
    // U48 onLevel reports the sweep under cell 1, quantized to 1/32. U47
    // caps the number toward white at .15 horizontally / .35 vertically;
    // its independent 700 ms ignition can lift it as far as .85.
    let pulse_width = if vertical {
        tab_width.min(10)
    } else {
        tab_width
    };
    let sweep_level = (pulse.sweep(1.0, pulse_width) * 32.0).round() / 32.0;
    let mut number = tint(
        number,
        theme.text(),
        pulse
            .whitecap
            .max(if vertical { 0.35 } else { 0.15 } * sweep_level),
    );
    if attention.is_none()
        && !busy
        && let Some(progress) = pulse.read_fade
    {
        let white = (1.0 - progress / 0.2).clamp(0.0, 1.0);
        number = tint(
            tint(number, theme.text(), white),
            tab_bg,
            progress * progress * (3.0 - 2.0 * progress),
        );
    }
    // U47's mounted spinner does not inherit the fallback text attributes.
    // Its box padding and question-attention layout inherit text.base;
    // other fallback blanks retain canvas white.
    let animated_indicator =
        busy && attention.is_none() && pulse.animations && indicators == TabIndicators::Status;
    let blank = Style::default()
        .fg(
            if animated_indicator || attention == Some(TabAttention::Question) {
                theme.text()
            } else {
                Color::Rgb(255, 255, 255)
            },
        )
        .bg(tab_bg);
    let label = match indicators {
        _ if home_slot => Some("+".to_string()),
        TabIndicators::Numbers => Some((index + 1).to_string()),
        TabIndicators::Status if attention == Some(TabAttention::Permission) => {
            Some("!".to_string())
        }
        TabIndicators::Status if attention == Some(TabAttention::Question) => Some("?".to_string()),
        TabIndicators::Status if busy => Some(TAB_SPINNER_FRAMES[animation.2 % 10].to_string()),
        TabIndicators::Status if pulse.unread.is_some() => Some("•".to_string()),
        TabIndicators::Status if compact => Some(
            title
                .trim_start()
                .graphemes(true)
                .next()
                .unwrap_or("U")
                .to_string(),
        ),
        TabIndicators::Status => None,
    };
    let mut spans = Vec::new();
    if let Some(label) = label {
        let color = if compact && selected {
            theme.text()
        } else if compact && indicators == TabIndicators::Status && pulse.unread.is_none() {
            if attention.is_some() {
                theme.hue("accent", 200).unwrap_or(theme.primary())
            } else if busy {
                theme.hue("interactive", 200).unwrap_or(theme.primary())
            } else {
                foreground
            }
        } else {
            number
        };
        let label_width = UnicodeWidthStr::width(label.as_str());
        let leading = if compact {
            (tab_width as usize).saturating_sub(label_width) / 2
        } else {
            number_width.saturating_sub(label_width)
        };
        spans.push(Span::styled(" ".repeat(leading), blank));
        let mut style = Style::default().fg(color).bg(tab_bg);
        if selected && !animated_indicator {
            style = style.add_modifier(Modifier::BOLD);
        }
        spans.push(Span::styled(label, style));
    } else {
        spans.push(Span::styled(" ".repeat(number_width), blank));
    }
    spans.push(Span::styled(" ", blank));
    if compact {
        return Line::from(spans);
    }
    for (index, (grapheme, separator)) in visible.iter().enumerate() {
        // U56 fades by visible grapheme ordinal, not display-cell position.
        let fade = |position: isize| {
            if position <= 0 {
                0.0
            } else {
                0.2 + 0.72 * (position - 1) as f32 / (TAB_TITLE_FADE_WIDTH - 1) as f32
            }
        };
        let opacity = if overflow && title_width > TAB_TITLE_FADE_WIDTH {
            (fade(TAB_TITLE_FADE_WIDTH as isize - index as isize) * animation.1).max(fade(
                index as isize - (visible.len() as isize - TAB_TITLE_FADE_WIDTH as isize) + 1,
            ))
        } else {
            0.0
        };
        let glow = tint(
            tab_bg,
            feedback,
            if vertical { 0.45 } else { 1.0 } * pulse.dim,
        );
        let title_glow = if vertical {
            pulse.title_glow
        } else {
            f32::from(u8::from(pulse.glows))
        };
        let foreground = tint(
            foreground,
            glow,
            0.12 * title_glow
                * tab_glow_intensity(
                    (number_width + 1 + index) as f32,
                    12.0_f32.min(f32::from(tab_width.saturating_sub(2).max(1))),
                ),
        );
        let faded = tint(foreground, tab_bg, opacity);
        let mut style = Style::default()
            .fg(if *separator {
                tint(faded, tab_bg, 0.55)
            } else {
                faded
            })
            .bg(tab_bg);
        if selected {
            style = style.add_modifier(Modifier::BOLD);
        }
        spans.push(Span::styled((*grapheme).to_owned(), style));
    }
    let pad = (tab_width as usize).saturating_sub(number_width + 1 + used);
    let padding = if attention == Some(TabAttention::Question) {
        blank
    } else {
        Style::default().bg(tab_bg)
    };
    if hovered && close.0 {
        if pad > 2 {
            spans.push(Span::styled(" ".repeat(pad - 2), padding));
        }
        spans.push(Span::styled(
            "✕",
            Style::default()
                .fg(if close.1 {
                    theme.text()
                } else if vertical {
                    theme.text_muted()
                } else {
                    tint(theme.text_muted(), theme.text(), 0.6)
                })
                .bg(tab_bg),
        ));
        spans.push(Span::styled(" ", padding));
    } else if pad > 0 {
        spans.push(Span::styled(" ".repeat(pad), padding));
    }
    Line::from(spans)
}

fn tab_background(
    theme: &Theme,
    selected: bool,
    hovered: bool,
    vertical: bool,
    compact: bool,
) -> Color {
    if vertical {
        if selected && !compact {
            theme
                .color("background.action.primary.$selected")
                .unwrap_or(theme.background_panel())
        } else if hovered || selected {
            theme
                .color("background.raised.high")
                .unwrap_or(theme.background_panel())
        } else {
            theme.background_panel()
        }
    } else if selected {
        theme.decrease(theme.background_panel())
    } else if hovered {
        theme
            .color("background.action.primary.$hovered")
            .unwrap_or(theme.background())
    } else {
        theme.background()
    }
}

/// U57 display-cell cursor skips a complete wide grapheme when the cursor is
/// inside it. Only the generated gap dot carries separator tint metadata.
fn marquee_parts(title: &str, width: usize, offset: usize) -> Vec<(&str, bool)> {
    if width == 0 {
        return Vec::new();
    }
    let scrolling = offset > 0 && UnicodeWidthStr::width(title) > width;
    let mut parts: Vec<_> = title.graphemes(true).map(|value| (value, false)).collect();
    if scrolling {
        parts.extend([(" ", false), ("·", true), (" ", false)]);
    }
    let cursor = if scrolling {
        offset % (UnicodeWidthStr::width(title) + 3)
    } else {
        0
    };
    let mut traversed = 0;
    let mut used = 0;
    let mut visible = Vec::new();
    for (value, separator) in parts.iter().chain(parts.iter()).copied() {
        let cells = UnicodeWidthStr::width(value);
        if traversed < cursor {
            traversed += cells;
            continue;
        }
        if used + cells > width {
            break;
        }
        visible.push((value, separator));
        used += cells;
        if !scrolling && visible.len() == parts.len() {
            break;
        }
    }
    visible
}

fn render_deck_tabs(
    frame: &mut Frame<'_>,
    state: &TuiState,
    theme: &Theme,
    area: Rect,
    strip: &layout::HorizontalTabStrip,
) {
    if area.height > 1 {
        frame.render_widget(
            Block::default().style(Style::default().bg(theme.background_panel())),
            area,
        );
    }
    let (tabs, active, _) = state.tab_presentation();
    let frame_area = frame.area();
    let highlighted = |index: usize| {
        (if state.home {
            index == tabs.len()
        } else {
            index == active
        }) || state.hovered_tab(frame_area) == Some(index)
    };
    let raised = theme.background_panel();
    let high = theme.color("background.raised.high").unwrap_or(raised);
    let add_hovered = strip
        .add
        .is_some_and(|add| state.tab_add_hovered(frame.area(), add));
    for marker in [strip.before_marker, strip.after_marker]
        .into_iter()
        .flatten()
    {
        let hidden = if Some(marker) == strip.before_marker {
            strip.before
        } else {
            strip.after
        };
        let text = if Some(marker) == strip.before_marker {
            format!("‹{hidden}")
        } else {
            format!(" {hidden}›")
        };
        frame.render_widget(
            Paragraph::new(text).style(Style::default().fg(theme.text_muted())),
            marker,
        );
    }
    for tab in &strip.tabs {
        if tab.rect.width == 0 {
            continue;
        }
        let home_slot = state.home && tab.index == tabs.len();
        let presentation = tabs.get(tab.index);
        let selected = if state.home {
            home_slot
        } else {
            tab.index == active
        };
        let hovered = state.hovered_tab(frame.area()) == Some(tab.index);
        let close = state.tab_close_overlay_cell(frame.area(), tab.index, tab.rect);
        let attention = state.tab_attention_for(tab.index);
        let position = state.tab_display_position(tab.index);
        if strip.compact && highlighted(tab.index) {
            // Static highlighted edges share the actual slot's clipped geometry;
            // adjacent highlighted slots join rather than exposing base fill.
            paint_rail_half_row(
                frame,
                area,
                tab.rect.y.saturating_sub(1),
                "▄",
                high,
                if position
                    .checked_sub(1)
                    .is_some_and(|previous| highlighted(state.tab_display_identity(previous)))
                {
                    high
                } else {
                    raised
                },
            );
            paint_rail_half_row(
                frame,
                area,
                tab.rect.bottom(),
                "▀",
                high,
                if position + 1 < tabs.len() + usize::from(state.home) {
                    if highlighted(state.tab_display_identity(position + 1)) {
                        high
                    } else {
                        raised
                    }
                } else if add_hovered {
                    high
                } else {
                    raised
                },
            );
        }
        frame.render_widget(
            Paragraph::new(deck_tab_line(
                theme,
                tab.rect.width,
                Some(state.tab_title(tab.index)),
                state.chrome.tab_indicators,
                state.tab_busy(tab.index),
                position,
                selected,
                home_slot || presentation.is_some_and(|p| p.home),
                hovered,
                (
                    close.is_some(),
                    close.is_some()
                        && state.mouse_position().is_some_and(|(x, y, area)| {
                            area == frame.area()
                                && y == tab.rect.y
                                && Some(x) == layout::tab_close_cell(tab.rect)
                        }),
                ),
                attention,
                state.tab_animation(tab.index),
                state.tab_pulse(tab.index),
                strip.vertical,
                strip.compact,
                state.tab_number_width(),
            ))
            .style(Style::default().bg(tab_background(
                theme,
                selected,
                hovered,
                strip.vertical,
                strip.compact,
            ))),
            tab.rect,
        );
        if strip.vertical && !strip.compact && tab.rect.height > 1 {
            let detail = presentation
                .and_then(|tab| tab.detail.as_deref())
                .unwrap_or("");
            let width = layout::tab_title_width(
                tab.rect.width,
                state.tab_number_width(),
                true,
                false,
                hovered,
            )
            .unwrap_or(0);
            let parts = marquee_parts(detail, width, 0);
            let bg = tab_background(theme, selected, hovered, true, false);
            let fg = tint(theme.text_muted(), bg, 0.35);
            let overflow = UnicodeWidthStr::width(detail) > width && width > TAB_TITLE_FADE_WIDTH;
            let mut spans = vec![Span::styled(
                " ".repeat(state.tab_number_width() + 1),
                Style::default().bg(bg),
            )];
            spans.extend(parts.iter().enumerate().map(|(index, (part, _))| {
                let end =
                    index as isize - (parts.len() as isize - TAB_TITLE_FADE_WIDTH as isize) + 1;
                let fade = if overflow && end > 0 {
                    0.2 + 0.72 * (end - 1) as f32 / (TAB_TITLE_FADE_WIDTH - 1) as f32
                } else {
                    0.0
                };
                Span::styled(
                    (*part).to_owned(),
                    Style::default().fg(tint(fg, bg, fade)).bg(bg),
                )
            }));
            frame.render_widget(
                Paragraph::new(Line::from(spans)).style(Style::default().bg(bg)),
                Rect::new(tab.rect.x, tab.rect.y + 1, tab.rect.width, 1),
            );
        }
        if !strip.compact {
            paint_tab_pulse(
                frame,
                tab.rect,
                theme,
                state.tab_pulse(tab.index),
                strip.vertical,
                if attention.is_none()
                    && state.tab_pulse(tab.index).unread == Some(TabUnread::Error)
                {
                    theme.error()
                } else {
                    theme.hue("accent", 200).unwrap_or(theme.primary())
                },
            );
        }
    }
    if let Some(add) = strip.add.filter(|rect| strip.vertical || rect.width == 3) {
        if strip.vertical {
            let bg = if add_hovered { high } else { raised };
            let fg = if add_hovered {
                theme.text()
            } else {
                tint(
                    theme
                        .color("text.formfield.base")
                        .unwrap_or(theme.text_muted()),
                    raised,
                    0.55,
                )
            };
            let line = if strip.compact {
                Line::from(Span::styled("+", Style::default().fg(fg)))
            } else {
                Line::from(vec![
                    Span::raw(" "),
                    Span::styled("+ ", Style::default().fg(fg)),
                    Span::styled(
                        NEW_SESSION_TAB_TITLE,
                        Style::default().fg(if add_hovered {
                            theme.text()
                        } else {
                            theme.text_muted()
                        }),
                    ),
                ])
            };
            if strip.compact && add_hovered {
                paint_rail_half_row(
                    frame,
                    area,
                    add.y.saturating_sub(1),
                    "▄",
                    high,
                    if strip.tabs.last().is_some_and(|tab| highlighted(tab.index)) {
                        high
                    } else {
                        raised
                    },
                );
                paint_rail_half_row(frame, area, add.bottom(), "▀", high, raised);
            }
            frame.render_widget(
                Paragraph::new(line)
                    .alignment(if strip.compact {
                        Alignment::Center
                    } else {
                        Alignment::Left
                    })
                    .style(Style::default().bg(bg)),
                add,
            );
        } else {
            // session-tabs.tsx:1744-1752: the entire " + " control, including
            // padding, shares the hovered text and action background tokens.
            let hovered = state.tab_add_hovered(frame.area(), add);
            frame.render_widget(
                Paragraph::new(" + ").alignment(Alignment::Left).style(
                    Style::default()
                        .fg(if hovered {
                            theme.text()
                        } else {
                            theme.text_muted()
                        })
                        .bg(if hovered {
                            theme
                                .color("background.action.primary.$hovered")
                                .unwrap_or(theme.background())
                        } else {
                            theme.background()
                        }),
                ),
                add,
            );
        }
    }
    if let Some(search) = strip.search {
        let hovered = state.panel() == &crate::app::TuiPanel::None
            && state.mouse_position().is_some_and(|(x, y, pointer_area)| {
                pointer_area == frame.area() && search.contains((x, y).into())
            });
        let below = strip.tabs.first().is_some_and(|tab| highlighted(tab.index))
            || (strip.tabs.is_empty() && add_hovered);
        paint_rail_half_row(
            frame,
            area,
            search.y.saturating_sub(1),
            "▄",
            if hovered { high } else { raised },
            raised,
        );
        frame.render_widget(
            Paragraph::new(Span::styled(
                "⌕",
                Style::default().fg(theme.action_secondary()),
            ))
            .alignment(Alignment::Center)
            .style(Style::default().bg(if hovered { high } else { raised })),
            search,
        );
        // The controls' separator is above tab edges in the pinned component.
        paint_rail_half_row(
            frame,
            area,
            search.bottom(),
            if hovered {
                "▀"
            } else if below {
                "▄"
            } else {
                " "
            },
            high,
            if hovered && below { high } else { raised },
        );
    }
}

fn paint_rail_half_row(
    frame: &mut Frame<'_>,
    area: Rect,
    y: u16,
    symbol: &str,
    fg: Color,
    bg: Color,
) {
    if area.width > 0 && y >= area.y && y < area.bottom() {
        frame.render_widget(
            Paragraph::new(symbol.repeat(usize::from(area.width)))
                .style(Style::default().fg(fg).bg(bg)),
            Rect::new(area.x, y, area.width, 1),
        );
    }
}

/// U48 first quantizes each theme tint into an RGBA stage color, then mixes
/// glow → sweep → edge flash → completion in floating point. Only that
/// compositing chain waits until the final truecolor cell to round.
fn blend_tab_pulse_color(background: Color, layers: [(Color, f32, f32); 4]) -> Color {
    let Color::Rgb(r, g, b) = background else {
        return background;
    };
    let mut channels = [f32::from(r), f32::from(g), f32::from(b)];
    let base = channels;
    for (color, stop, opacity) in layers {
        let Color::Rgb(r, g, b) = color else { continue };
        for ((channel, base), overlay) in channels.iter_mut().zip(base).zip([r, g, b]) {
            let overlay = (base + (f32::from(overlay) - base) * stop).round();
            *channel += (overlay - *channel) * opacity;
        }
    }
    Color::Rgb(
        channels[0].round() as u8,
        channels[1].round() as u8,
        channels[2].round() as u8,
    )
}

fn paint_tab_pulse(
    frame: &mut Frame<'_>,
    rect: Rect,
    theme: &Theme,
    pulse: TabPulseFrame,
    vertical: bool,
    feedback: Color,
) {
    let width = if vertical {
        rect.width.min(10)
    } else {
        rect.width
    };
    for dy in 0..if vertical { rect.height.min(2) } else { 1 } {
        for dx in 0..width {
            let cell = &mut frame.buffer_mut()[(rect.x + dx, rect.y + dy)];
            let background = cell.bg;
            let accent = feedback;
            let (running, flash_stop, glow) = if !vertical {
                (0.45, 0.65, pulse.dim)
            } else if dy == 0 {
                (0.25, 0.7, 0.45 * pulse.dim)
            } else {
                (0.13, 0.42, 0.25 * pulse.dim)
            };
            let flash_opacity = pulse.flash
                * if vertical {
                    tab_glow_intensity(
                        f32::from(dx),
                        8.0_f32.min(f32::from(width.saturating_sub(2).max(1))),
                    )
                } else {
                    1.0
                };
            cell.bg = blend_tab_pulse_color(
                background,
                [
                    (
                        accent,
                        glow,
                        pulse.glow_at(f32::from(dx), width, if dy == 0 { 12.0 } else { 10.0 }),
                    ),
                    (
                        theme.text(),
                        running,
                        0.14 * pulse.sweep(f32::from(dx), width),
                    ),
                    (theme.text(), flash_stop, flash_opacity),
                    (accent, if vertical { glow } else { 1.0 }, pulse.completion),
                ],
            );
        }
    }
}

#[cfg(test)]
fn render_single_tab(
    frame: &mut Frame<'_>,
    theme: &Theme,
    area: Rect,
    strip: &layout::HorizontalTabStrip,
    title: Option<&str>,
    indicators: TabIndicators,
    busy: bool,
) {
    if area.height == 0 || area.width == 0 {
        return;
    }
    if area.height > 1 {
        frame.render_widget(
            Block::default().style(Style::default().bg(theme.background_panel())),
            area,
        );
    }
    if let Some(tab) = strip.tabs.first().filter(|tab| tab.rect.width > 0) {
        frame.render_widget(
            Paragraph::new(tab_line(theme, tab.rect.width, title, indicators, busy)),
            tab.rect,
        );
    }
}

#[cfg(test)]
fn render_tabs(
    frame: &mut Frame<'_>,
    theme: &Theme,
    area: Rect,
    title: Option<&str>,
    indicators: TabIndicators,
    busy: bool,
) {
    let strip = layout::horizontal_tab_strip(area, 1, Some(0), 0, false);
    render_single_tab(frame, theme, area, &strip, title, indicators, busy);
}

fn render_session(frame: &mut Frame<'_>, state: &TuiState, theme: &Theme, area: Rect) {
    if state.home {
        render_home(frame, state, theme, area);
        return;
    }
    let regions = session_regions(state, area, frame.area().height);
    render_transcript(frame, state, regions.transcript, frame.area().width);
    if state.approvals.active().is_some() || state.composer_open() {
        return;
    }
    render_status(frame, state, theme, regions.status);
    if state.questions.active().is_some() {
        return;
    }
    render_prompt(
        frame,
        state,
        theme,
        regions.prompt,
        regions.underline,
        area.width,
    );
    render_footer(frame, state, theme, regions.footer, area.width);
    render_slash(frame, state, theme, regions.prompt);
    render_mentions(frame, state, theme, regions.prompt);
}

fn prompt_lines(state: &TuiState, width: u16) -> Vec<crate::styled::Line> {
    let pad = layout::session_padding(width);
    let text_width = width.saturating_sub(4 * pad + 1).max(1);
    state
        .prompt_layout(text_width as usize)
        .0
        .into_iter()
        .map(|row| {
            crate::styled::Line::new(
                row.spans
                    .into_iter()
                    .map(|(text, selected, _)| {
                        crate::styled::Span::styled(
                            text,
                            if selected {
                                Style::default().add_modifier(Modifier::REVERSED)
                            } else {
                                Style::default()
                            },
                        )
                    })
                    .collect(),
            )
        })
        .collect()
}

/// One bounded projection for painting and mouse ownership, after rail/terminal splits.
pub(crate) struct SidebarLayout {
    pub pane: Rect,
    title: Rect,
    pub body: Rect,
    footer: Rect,
    title_rows: Vec<(String, bool)>,
    pub content_height: usize,
    pub offset: usize,
    pub header: Option<Rect>,
    pub rows: Vec<(Rect, usize)>,
}

pub(crate) fn sidebar_layout(state: &TuiState, frame: Rect) -> Option<SidebarLayout> {
    let route = crate::terminal_view::split(state, shell_regions(state, frame).session).0;
    let main = session_main(state, route);
    if main.width == route.width {
        return None;
    }
    let pane = Rect::new(
        main.right(),
        main.y,
        layout::SESSION_SIDEBAR_WIDTH,
        main.height,
    );
    Some(sidebar_layout_for_pane(state, pane))
}

fn sidebar_layout_for_pane(state: &TuiState, pane: Rect) -> SidebarLayout {
    let inner = Rect::new(
        pane.x.saturating_add(2.min(pane.width)),
        pane.y.saturating_add(1.min(pane.height)),
        pane.width.saturating_sub(4),
        pane.height.saturating_sub(2),
    );
    let title_rows = wrap_sidebar_title(
        state.session_title.as_deref().unwrap_or(UNTITLED_SESSION),
        inner.width.saturating_sub(2) as usize,
    );
    let footer = Rect::new(
        inner.x,
        inner.bottom().saturating_sub(u16::from(inner.height > 0)),
        inner.width,
        inner.height.min(1),
    );
    let title = Rect::new(
        inner.x,
        inner.y,
        inner.width.saturating_sub(2),
        (title_rows
            .len()
            .min(inner.height.saturating_sub(2) as usize)) as u16,
    );
    let body_end = footer.y.saturating_sub(1).max(inner.y);
    let body_y = title.bottom().saturating_add(1).min(body_end);
    let body = Rect::new(
        inner.x,
        body_y,
        inner.width.saturating_sub(1),
        body_end.saturating_sub(body_y),
    );
    let context_height = state
        .context_usage()
        .filter(|(tokens, _)| *tokens > 0)
        .map_or(0, |(_, limit)| 2 + usize::from(limit.is_some()));
    let servers = state.sidebar_mcp_servers();
    let expanded = servers.len() <= 2 || state.sidebar_mcp_open();
    let mcp_start = context_height + usize::from(context_height > 0);
    let content_height = if servers.is_empty() {
        context_height
    } else {
        mcp_start + 1 + if expanded { servers.len() } else { 0 }
    };
    let offset = state
        .sidebar_scroll()
        .min(content_height.saturating_sub(body.height as usize));
    let row_rect = |row: usize| {
        (body.width > 0 && row >= offset && row < offset + body.height as usize)
            .then(|| Rect::new(body.x, body.y + (row - offset) as u16, body.width, 1))
    };
    let header = (!servers.is_empty()).then(|| row_rect(mcp_start)).flatten();
    let rows = if expanded {
        (0..servers.len())
            .filter_map(|index| row_rect(mcp_start + 1 + index).map(|rect| (rect, index)))
            .collect()
    } else {
        Vec::new()
    };
    SidebarLayout {
        pane,
        title,
        body,
        footer,
        title_rows,
        content_height,
        offset,
        header,
        rows,
    }
}

fn sidebar_text_rows(
    state: &TuiState,
    theme: &Theme,
    layout: &SidebarLayout,
) -> Vec<(Rect, crate::styled::Line)> {
    let first = layout.title.y;
    let mut result: Vec<_> = (first..layout.footer.bottom())
        .map(|y| {
            (
                Rect::new(layout.footer.x, y, layout.footer.width, 1),
                crate::styled::Line::default(),
            )
        })
        .collect();
    let title_style = Style::default()
        .fg(theme.text())
        .add_modifier(Modifier::BOLD);
    let title: Vec<Line<'static>> = layout
        .title_rows
        .iter()
        .map(|(t, wrapped_at_space)| {
            let mut line = Line::styled(t.clone(), title_style);
            if *wrapped_at_space {
                // The title_shimmer renders one bold text node: the original
                // separator before the next word remains on the preceding row.
                line.spans.push(Span::styled(" ", title_style));
            }
            line
        })
        .collect();
    for (index, line) in title
        .into_iter()
        .take(layout.title.height as usize)
        .enumerate()
    {
        let rect = Rect::new(
            layout.title.x,
            layout.title.y + index as u16,
            layout.title.width,
            1,
        );
        result[(rect.y - first) as usize] = (rect, selection_line(line, rect.width));
    }
    let mut lines = Vec::new();
    if let Some((tokens, limit)) = state.context_usage().filter(|(tokens, _)| *tokens > 0) {
        lines.push(Line::styled("Context", title_style));
        lines.push(Line::styled(
            format!("{} tokens", thousands(tokens)),
            Style::default().fg(theme.text_muted()),
        ));
        if let Some(limit) = limit {
            lines.push(Line::styled(
                format!(
                    "{}% used",
                    (tokens as f64 / limit as f64 * 100.0).round() as u64
                ),
                Style::default().fg(theme.text_muted()),
            ));
        }
    }
    let servers = state.sidebar_mcp_servers();
    if !servers.is_empty() {
        if !lines.is_empty() {
            lines.push(Line::default());
        }
        let mut header = Vec::new();
        if servers.len() > 2 {
            header.push(Span::styled(
                if state.sidebar_mcp_open() {
                    "▼"
                } else {
                    "▶"
                },
                Style::default().fg(theme.text()),
            ));
            header.push(Span::raw(" "));
        }
        header.push(Span::styled("MCP", title_style));
        if !state.sidebar_mcp_open() {
            let active = servers
                .iter()
                .filter(|server| server.status == McpStatus::Connected)
                .count();
            let errors = servers
                .iter()
                .filter(|server| matches!(server.status, McpStatus::Failed | McpStatus::NeedsAuth))
                .count();
            let errors = match errors {
                0 => String::new(),
                1 => ", 1 error".into(),
                n => format!(", {n} errors"),
            };
            header.push(Span::styled(
                format!(" ({active} active{errors})"),
                Style::default().fg(theme.text_muted()),
            ));
        }
        lines.push(Line::from(header));
        if servers.len() <= 2 || state.sidebar_mcp_open() {
            for server in servers {
                let (label, color) = match server.status {
                    McpStatus::Connected => ("Connected", theme.success()),
                    McpStatus::Pending => ("Connecting", theme.text_muted()),
                    McpStatus::Disabled => ("Disabled", theme.text_muted()),
                    McpStatus::Failed => ("Error", theme.error()),
                    McpStatus::NeedsAuth => ("Sign in", theme.warning()),
                };
                let name_width = (layout.body.width as usize).saturating_sub(3 + label.len());
                let mut used = 0;
                let name: String = server
                    .name
                    .graphemes(true)
                    .take_while(|grapheme| {
                        let width = UnicodeWidthStr::width(*grapheme);
                        if used + width > name_width {
                            return false;
                        }
                        used += width;
                        true
                    })
                    .collect();
                lines.push(Line::from(vec![
                    Span::styled("•", Style::default().fg(color)),
                    Span::raw(" "),
                    Span::styled(name, title_style),
                    Span::raw(" ".repeat(name_width - used + 1)),
                    Span::styled(
                        label,
                        Style::default().fg(if server.status == McpStatus::Failed {
                            theme.error()
                        } else {
                            theme.text_muted()
                        }),
                    ),
                ]));
            }
        }
    }
    for (index, line) in lines
        .into_iter()
        .skip(layout.offset)
        .take(layout.body.height as usize)
        .enumerate()
    {
        let rect = Rect::new(
            layout.body.x,
            layout.body.y + index as u16,
            layout.body.width,
            1,
        );
        result[(rect.y - first) as usize] = (rect, selection_line(line, rect.width));
    }
    if layout.footer.height > 0 {
        result[(layout.footer.y - first) as usize] = (
            layout.footer,
            crate::styled::Line::styled(
                compact_path(
                    state
                        .chrome
                        .location
                        .as_deref()
                        .unwrap_or("Location unknown"),
                    layout.footer.width as usize,
                ),
                Style::default().fg(theme.text_muted()),
            ),
        );
    }
    result
}

fn selection_line(line: Line<'static>, width: u16) -> crate::styled::Line {
    crate::styled::Line::new(
        clip_footer_spans(line.spans, width as usize)
            .into_iter()
            .map(|span| {
                crate::styled::Span::styled(span.content.into_owned(), line.style.patch(span.style))
            })
            .collect(),
    )
}

fn render_sidebar(frame: &mut Frame<'_>, state: &TuiState, theme: &Theme, layout: &SidebarLayout) {
    frame.render_widget(
        Block::default().style(Style::default().bg(theme.background_panel())),
        layout.pane,
    );
    let rows = state.paint_text(
        crate::app::text_selection::TextSource::Sidebar,
        frame.area(),
        sidebar_text_rows(state, theme, layout),
    );
    for (rect, line) in rows {
        frame.render_widget(Paragraph::new(line.into_ratatui()), rect);
    }
    if layout.body.height > 0 && layout.content_height > layout.body.height as usize {
        let mut scroll = ScrollbarState::new(layout.content_height)
            .position(layout.offset)
            .viewport_content_length(layout.body.height as usize);
        frame.render_stateful_widget(
            Scrollbar::new(ScrollbarOrientation::VerticalRight)
                .begin_symbol(None)
                .end_symbol(None)
                .track_symbol(None)
                .thumb_style(Style::default().fg(theme.scrollbar())),
            Rect::new(layout.body.right(), layout.body.y, 1, layout.body.height),
            &mut scroll,
        );
    }
    state.remember_sidebar_paint(frame.area(), layout);
}

fn thousands(n: u64) -> String {
    let s = n.to_string();
    s.chars()
        .enumerate()
        .fold(String::new(), |mut out, (i, c)| {
            if i > 0 && (s.len() - i).is_multiple_of(3) {
                out.push(',');
            }
            out.push(c);
            out
        })
}

fn home_prompt_geometry(state: &TuiState, frame: Rect, area: Rect) -> (u16, Rect, Rect, Rect) {
    let width = area
        .width
        .saturating_sub(2 * layout::session_padding(area.width))
        .min(75);
    let x = area.x + area.width.saturating_sub(width).div_ceil(2);
    let input_height = (prompt_lines(state, width + 2 * layout::session_padding(area.width)).len()
        as u16)
        .min((frame.height / 3).max(6))
        .max(1);
    let h = input_height + 3;
    let logo_height = home_logo(Theme::dark(), area.width, area.height).len() as u16;
    let footer_rows = home_footer_padding(state, frame, area).map_or(0, |padding| {
        2 * padding + u16::from(area.width >= 64 || state.mcp_status_counts().is_some())
    });
    let centered_height = area.height.saturating_sub(footer_rows);
    // The pinned footer reduces the bridge spacer's available height. Once
    // the spacer is gone, the fixed-height prompt may overflow into the
    // footer's rows and is clipped only at the bottom of Home.
    let spacer_budget = if state.is_opencode() {
        centered_height
    } else {
        area.height
    };
    let top_spacer = 3.min(spacer_budget.saturating_sub(h + logo_height + 4));
    let y = area.y + centered_height.saturating_sub(h + logo_height + 6) / 2 + top_spacer;
    let prompt_y = (y + logo_height + 2).min(area.bottom());
    let body = Rect::new(
        x,
        prompt_y,
        width,
        h.min(area.bottom().saturating_sub(prompt_y)),
    );
    let underline = Rect::new(
        x,
        body.bottom(),
        width,
        u16::from(body.bottom() < area.bottom()),
    );
    let footer = Rect::new(
        x,
        underline.bottom(),
        width,
        u16::from(underline.bottom() < area.bottom()),
    );
    (y, body, underline, footer)
}

/// Geometry shared by painting and source validation, including narrow Home MCP layout.
pub(crate) fn prompt_text_geometry(state: &TuiState, frame: Rect) -> (Rect, Rect, u16) {
    let main = prompt_main(state, frame);
    let (body, footer, terminal_width) = if state.home {
        let (_, body, _, footer) = home_prompt_geometry(state, frame, main);
        (
            body,
            footer,
            body.width + 2 * layout::session_padding(main.width),
        )
    } else {
        let regions = session_regions(state, main, frame.height);
        (regions.prompt, regions.footer, main.width)
    };
    let pad = layout::session_padding(terminal_width);
    (
        Rect::new(
            body.x.saturating_add(1 + pad),
            body.y.saturating_add(1),
            body.width.saturating_sub(1 + 2 * pad),
            body.height.saturating_sub(3),
        ),
        footer,
        main.width,
    )
}

pub(crate) fn selectable_rows(
    state: &TuiState,
    frame: Rect,
    source: crate::app::text_selection::TextSource,
) -> Option<Vec<(Rect, crate::styled::Line)>> {
    use crate::app::text_selection::TextSource;
    match source {
        TextSource::Sidebar => sidebar_layout(state, frame)
            .map(|layout| sidebar_text_rows(state, Theme::dark(), &layout)),
        TextSource::Location => {
            let (_, rect, width) = prompt_text_geometry(state, frame);
            let (_, _, line) = footer_projection(state, Theme::dark(), rect.width, width);
            line.filter(|_| !rect.is_empty()).map(|line| {
                vec![(
                    Rect::new(rect.x, rect.y, line.width() as u16, 1),
                    selection_line(line, rect.width),
                )]
            })
        }
    }
}

fn render_home(frame: &mut Frame<'_>, state: &TuiState, theme: &Theme, area: Rect) {
    let (y, body, underline, footer) = home_prompt_geometry(state, frame.area(), area);
    let logo = home_logo(theme, area.width, area.height);
    let logo_width = logo.iter().map(Line::width).max().unwrap_or(0) as u16;
    let logo_height = logo.len() as u16;
    frame.render_widget(
        Paragraph::new(logo),
        Rect::new(
            area.x + area.width.saturating_sub(logo_width).div_ceil(2),
            y,
            logo_width.min(area.width),
            logo_height.min(area.bottom().saturating_sub(y)),
        ),
    );
    render_prompt(
        frame,
        state,
        theme,
        body,
        underline,
        body.width + 2 * layout::session_padding(area.width),
    );
    render_footer(frame, state, theme, footer, area.width);
    render_slash(frame, state, theme, body);
    render_mentions(frame, state, theme, body);
    if let Some((rect, line)) = home_mcp_slot(state, theme, frame.area(), area) {
        frame.render_widget(
            Paragraph::new(line).style(
                Style::default()
                    .fg(Color::Rgb(255, 255, 255))
                    .bg(theme.background()),
            ),
            rect,
        );
    }
    // The version slot is shown only at widths >= 64 (`homeFooterVisibility`).
    if area.width >= 64
        && let Some(y) = home_footer_y(state, frame.area(), area)
    {
        let version = env!("CARGO_PKG_VERSION");
        let row_width = area.width.saturating_sub(2);
        let version_width = version.len() as u16;
        frame.render_widget(
            Paragraph::new(version).style(Style::default().fg(theme.text_muted())),
            Rect::new(
                area.x + row_width.saturating_sub(version_width),
                y,
                row_width.min(version_width),
                1,
            ),
        );
    }
}

/// Pinned Home footer's live MCP item; command visibility follows viewport width.
fn home_mcp_slot(
    state: &TuiState,
    theme: &Theme,
    frame: Rect,
    area: Rect,
) -> Option<(Rect, Line<'static>)> {
    if !state.home {
        return None;
    }
    let y = home_footer_y(state, frame, area)?;
    let (connected, failed) = state.mcp_status_counts()?;
    let (label, color) = if failed > 0 {
        (format!("{failed} MCP failed"), theme.error())
    } else {
        (
            format!("{connected} MCP"),
            if connected > 0 {
                theme.success()
            } else {
                theme.text_muted()
            },
        )
    };
    let mut spans = vec![
        Span::styled("⊙ ", Style::default().fg(color)),
        Span::styled(label, Style::default().fg(theme.text())),
    ];
    if area.width >= 64 {
        spans.push(Span::raw(" "));
        spans.push(Span::styled(
            "/mcps",
            Style::default().fg(theme.text_muted()),
        ));
    }
    let line = Line::from(spans);
    let rect = Rect::new(area.x + 2, y, line.width() as u16, 1);
    Some((rect, line))
}

/// The padding on each side of a mounted pinned Home footer.
fn home_footer_padding(state: &TuiState, frame: Rect, area: Rect) -> Option<u16> {
    let (viewport, min_height) = if state.is_opencode() {
        (frame, 14)
    } else {
        (area, 12)
    };
    (viewport.width >= 44 && viewport.height >= min_height)
        .then_some(u16::from(viewport.height >= 16))
}

fn home_footer_y(state: &TuiState, frame: Rect, area: Rect) -> Option<u16> {
    let padding = home_footer_padding(state, frame, area)?;
    (area.height > padding).then(|| area.bottom() - padding - 1)
}

/// The exact drawn item, not the whole footer row, owns MCP modal activation.
pub(crate) fn home_mcp_rect(state: &TuiState, frame: Rect) -> Option<Rect> {
    home_mcp_slot(state, Theme::dark(), frame, prompt_main(state, frame)).map(|(rect, _)| rect)
}

/// Upstream logo.ts/component/logo.tsx glyphs; theme-derived shadow cells.
fn home_logo(theme: &Theme, width: u16, height: u16) -> Vec<Line<'static>> {
    if height < 12 {
        return Vec::new();
    }
    let left = [
        "                   ",
        "█▀▀█ █▀▀█ █▀▀█ █▀▀▄",
        "█__█ █__█ █^^^ █__█",
        "▀▀▀▀ █▀▀▀ ▀▀▀▀ ▀~~▀",
    ];
    let right = [
        "             ▄     ",
        "█▀▀▀ █▀▀█ █▀▀█ █▀▀█",
        "█___ █__█ █__█ █^^^",
        "▀▀▀▀ ▀▀▀▀ ▀▀▀▀ ▀▀▀▀",
    ];
    let part = |s: &str, fg, bold| {
        let shadow = tint(theme.background(), fg, 0.25);
        s.chars()
            .map(|c| {
                let mut style = Style::default().fg(fg);
                if bold {
                    style = style.add_modifier(Modifier::BOLD);
                }
                let glyph = match c {
                    '_' => {
                        style = style.bg(shadow);
                        ' '
                    }
                    '^' => {
                        style = style.bg(shadow);
                        '▀'
                    }
                    '~' => {
                        style = style.fg(shadow);
                        '▀'
                    }
                    c => c,
                };
                Span::styled(glyph.to_string(), style)
            })
            .collect::<Vec<_>>()
    };
    if width < 22 {
        return ["█▀▀█", "█__█", "▀▀▀▀"]
            .iter()
            .map(|s| Line::from(part(s, theme.text(), true)))
            .collect();
    }
    if width < 44 {
        return left[1..]
            .iter()
            .map(|s| Line::from(part(s, theme.text_muted(), false)))
            .chain(
                right
                    .iter()
                    .map(|s| Line::from(part(s, theme.text(), true))),
            )
            .collect();
    }
    left.iter()
        .zip(right)
        .map(|(l, r)| {
            let mut spans = part(l, theme.text_muted(), false);
            spans.push(Span::raw(" "));
            spans.extend(part(r, theme.text(), true));
            Line::from(spans)
        })
        .collect()
}

fn take_cells(text: &str, width: usize) -> String {
    let mut used = 0;
    text.chars()
        .take_while(|c| {
            used += crate::styled::char_width(*c);
            used <= width
        })
        .collect()
}

/// Keep the basename and as much of the trailing Location as fits.
fn compact_path(path: &str, width: usize) -> String {
    if text_width(path) <= width {
        return path.to_string();
    }
    let prefix = if path.starts_with('/') {
        "/…/"
    } else {
        "…/"
    };
    let mut segments = path.split('/').filter(|s| !s.is_empty()).rev();
    let Some(base) = segments.next() else {
        return take_cells(path, width);
    };
    let available = width.saturating_sub(text_width(prefix));
    if text_width(base) > available {
        return take_cells(
            &format!("{prefix}{}…", take_cells(base, available.saturating_sub(1))),
            width,
        );
    }
    let mut tail = base.to_string();
    for segment in segments {
        let remaining = width.saturating_sub(text_width(prefix) + text_width(&tail) + 1);
        if text_width(segment) > remaining {
            if remaining > 1 {
                tail = format!("{}…/{tail}", take_cells(segment, remaining - 1));
            }
            break;
        }
        tail = format!("{segment}/{tail}");
    }
    take_cells(&format!("{prefix}{tail}"), width)
}

/// Sticky scroll: long history pins to the newest row; short history starts
/// at the top (independently captured in recovery-v03/v03-attempt-04).
/// (`routes/session/index.tsx:1299-1300` `stickyScroll stickyStart="bottom"`).
/// Rows come from the upstream message renderer ([`crate::messages`]) and are
/// wrapped to the content width before the sticky slice.
fn render_transcript(frame: &mut Frame<'_>, state: &TuiState, area: Rect, terminal_width: u16) {
    if area.height == 0 || area.width == 0 {
        return;
    }
    let (lines, total, scroll, targets) =
        state.visible_transcript_at_viewport_with_targets(area.width, terminal_width, area.height);
    state.observe_transcript_viewport(area.width, terminal_width, area.height, total, scroll);
    let painted =
        state.paint_transcript_rows(area, &lines, total, scroll, Some(frame.area()), &targets);
    paint_rows(frame.buffer_mut(), area, painted);
}

/// One painted transcript row: its source line, the cells under it before
/// painting and the resulting cells.
struct PaintedRow {
    rect: Rect,
    line: crate::styled::Line,
    before: Vec<ratatui::buffer::Cell>,
    after: Vec<ratatui::buffer::Cell>,
}

thread_local! {
    /// Rows painted by the previous frame on this UI thread. Streaming and
    /// spinner frames change a few rows; the rest copy their cells instead of
    /// re-segmenting every grapheme of the viewport.
    static PAINTED_ROWS: std::cell::RefCell<Vec<PaintedRow>> =
        const { std::cell::RefCell::new(Vec::new()) };
}

/// Exactly `Paragraph::new(lines)` over `area` (no wrap): rows are independent
/// truncated lines, and rows past the text keep their cells. A row whose line,
/// position and underlying cells equal the previous frame's reuses its cells.
fn paint_rows(
    buf: &mut ratatui::buffer::Buffer,
    area: Rect,
    lines: Vec<std::borrow::Cow<'_, crate::styled::Line>>,
) {
    use ratatui::widgets::Widget as _;
    let area = area.intersection(buf.area);
    if area.is_empty() {
        return;
    }
    PAINTED_ROWS.with_borrow_mut(|cache| {
        let rows = lines.len().min(usize::from(area.height));
        cache.truncate(rows);
        for (row, line) in lines.into_iter().take(rows).enumerate() {
            let rect = Rect::new(area.x, area.y + row as u16, area.width, 1);
            let start = buf.index_of(rect.x, rect.y);
            let cells = start..start + usize::from(rect.width);
            if let Some(painted) = cache.get(row)
                && painted.rect == rect
                && painted.line == *line
                && buf.content[cells.clone()] == painted.before[..]
            {
                buf.content[cells].clone_from_slice(&painted.after);
                continue;
            }
            let before = buf.content[cells.clone()].to_vec();
            Paragraph::new(crate::styled::Line::clone(&line).into_ratatui()).render(rect, buf);
            let painted = PaintedRow {
                rect,
                line: line.into_owned(),
                before,
                after: buf.content[cells].to_vec(),
            };
            if let Some(slot) = cache.get_mut(row) {
                *slot = painted;
            } else {
                cache.push(painted);
            }
        }
    });
}

/// Height-1 right-aligned status row (`routes/session/index.tsx:1331-1350`).
fn render_status(frame: &mut Frame<'_>, state: &TuiState, theme: &Theme, area: Rect) {
    let Some(line) = status_line(state, theme) else {
        return;
    };
    frame.render_widget(Paragraph::new(line).alignment(Alignment::Right), area);
}

fn status_line(state: &TuiState, theme: &Theme) -> Option<Line<'static>> {
    // `text.action.secondary.base` (`routes/session/index.tsx:1344-1348`).
    (state.display_scroll() > 0).then(|| {
        Line::styled(
            JUMP_TO_LATEST,
            Style::default().fg(theme.action_secondary()),
        )
    })
}

/// `autocomplete.tsx:822-825,851-952`: up to ten rows above the prompt,
/// split side borders, raised surface and the focused primary-action row.
fn render_slash(frame: &mut Frame<'_>, state: &TuiState, theme: &Theme, body: Rect) {
    let Some(options) = state.slash_options() else {
        return;
    };
    let height = (options.len().clamp(1, 10) as u16).min(body.y.saturating_sub(frame.area().y));
    let area = Rect::new(body.x, body.y.saturating_sub(height), body.width, height);
    if area.width < 3 || area.height == 0 {
        return;
    }
    let bg = theme.background_raised_high();
    // Background styles do not replace symbols already painted by the Home logo.
    frame.render_widget(Clear, area);
    frame.render_widget(Block::default().style(Style::default().bg(bg)), area);
    frame.render_widget(
        Block::default()
            .borders(Borders::LEFT | Borders::RIGHT)
            .border_set(border::Set {
                vertical_left: "┃",
                vertical_right: "┃",
                ..border::PLAIN
            })
            .border_style(Style::default().fg(theme.border())),
        area,
    );
    let selected = state.slash_selected(options.len());
    let offset = selected.saturating_sub(area.height as usize - 1);
    for (row, option) in options
        .iter()
        .skip(offset)
        .take(area.height as usize)
        .enumerate()
    {
        let focused = row + offset == selected;
        let style = if focused {
            Style::default()
                .fg(theme
                    .color("text.action.primary.$focused")
                    .unwrap_or(theme.text()))
                .bg(theme
                    .color("background.action.primary.$focused")
                    .unwrap_or(bg))
        } else {
            Style::default().fg(theme.text()).bg(bg)
        };
        let rect = Rect::new(area.x + 1, area.y + row as u16, area.width - 2, 1);
        frame.render_widget(Block::default().style(style), rect);
        let label = format!(
            " /{}{}",
            option.name,
            " ".repeat(
                option
                    .display_width
                    .saturating_sub(1 + UnicodeWidthStr::width(option.name.as_str()))
            )
        );
        let label = clip_placeholder(&label, rect.width as usize);
        let remaining = (rect.width as usize).saturating_sub(UnicodeWidthStr::width(label));
        let description = format!(" {}", option.description);
        let description = clip_placeholder(&description, remaining);
        frame.render_widget(
            Paragraph::new(Line::from(vec![
                Span::styled(label, style),
                Span::styled(
                    description,
                    if focused {
                        style
                    } else {
                        style.fg(theme.text_muted())
                    },
                ),
            ]))
            .style(style),
            rect,
        );
    }
    if options.is_empty() {
        frame.render_widget(
            Paragraph::new(" No matching commands")
                .style(Style::default().fg(theme.text_muted()).bg(bg)),
            Rect::new(area.x + 1, area.y, area.width - 2, 1),
        );
    }
}

/// Bounded, owner-provided Location-relative paths above either composer.
fn render_mentions(frame: &mut Frame<'_>, state: &TuiState, theme: &Theme, body: Rect) {
    let Some(options) = state.mention_options() else {
        return;
    };
    let height = (options.paths.len().clamp(1, crate::app::MENTION_LIMIT) as u16)
        .min(body.y.saturating_sub(frame.area().y));
    let area = Rect::new(body.x, body.y.saturating_sub(height), body.width, height);
    if area.width < 3 || area.height == 0 {
        return;
    }
    let bg = theme.background_raised_high();
    // SplitBorder paints on the root surface, around the raised scrollbox.
    frame.render_widget(
        Block::default().style(Style::default().bg(theme.background())),
        area,
    );
    frame.render_widget(
        Block::default()
            .borders(Borders::LEFT | Borders::RIGHT)
            .border_set(border::Set {
                vertical_left: "┃",
                vertical_right: "┃",
                ..border::PLAIN
            })
            .border_style(Style::default().fg(theme.border()).bg(theme.background())),
        area,
    );
    let selected = state.mention_selected(options.paths.len());
    let offset = selected.saturating_sub(area.height as usize - 1);
    for (row, path) in options
        .paths
        .iter()
        .skip(offset)
        .take(area.height as usize)
        .enumerate()
    {
        let (fg, fill) = if row + offset == selected {
            (
                theme
                    .color("text.action.primary.$focused")
                    .unwrap_or(theme.text()),
                theme
                    .color("background.action.primary.$focused")
                    .unwrap_or(bg),
            )
        } else {
            (theme.text(), bg)
        };
        let rect = Rect::new(area.x + 1, area.y + row as u16, area.width - 2, 1);
        // OpenTUI box padding and flexGrow inherit the terminal's default
        // foreground, while the text child alone gets the focused text color.
        frame.render_widget(Block::default().style(Style::default().bg(fill)), rect);
        let content = clip_placeholder(path, rect.width.saturating_sub(1) as usize);
        frame.render_widget(
            Paragraph::new(content).style(Style::default().fg(fg).bg(fill)),
            Rect::new(
                rect.x + 1,
                rect.y,
                UnicodeWidthStr::width(content) as u16,
                1,
            ),
        );
    }
    if options.paths.is_empty() {
        frame.render_widget(
            Paragraph::new(" No matching files")
                .style(Style::default().fg(theme.text_muted()).bg(bg)),
            Rect::new(area.x + 1, area.y, area.width - 2, 1),
        );
    }
}

/// Prompt box: left `┃` border, interior on `decrease(background.raised.base)`,
/// `paddingTop=1`, textarea row, metadata rows, then the `╹`/`▀` underline
/// (`component/prompt/index.tsx:1650-1671,1856-1870`).
fn render_prompt(
    frame: &mut Frame<'_>,
    state: &TuiState,
    theme: &Theme,
    body: Rect,
    underline: Rect,
    terminal_width: u16,
) {
    let prompt_bg = theme.decrease(theme.background_panel());
    let border_style = Style::default().fg(if state.leader_pending() {
        theme.border()
    } else if state.prompt_shell_mode() {
        theme
            .color("text.action.primary.$selected")
            .unwrap_or(theme.border_active())
    } else {
        state
            .composer_agent()
            .map_or(theme.border(), |a| state.agent_color(Some(a)))
    });
    let input_fg = if state.leader_pending() {
        theme.text_muted()
    } else {
        theme.text()
    };
    if body.height > 0 && body.width > 0 {
        frame.render_widget(
            Block::default()
                .borders(Borders::LEFT)
                .border_set(PROMPT_BORDER)
                .border_style(border_style),
            body,
        );
        let interior = Rect {
            x: body.x.saturating_add(1),
            width: body.width.saturating_sub(1),
            ..body
        };
        frame.render_widget(
            Block::default().style(Style::default().bg(prompt_bg)),
            interior,
        );
        let pad = layout::session_padding(terminal_width);
        let text_x = interior.x.saturating_add(pad);
        let text_width = interior.width.saturating_sub(pad.saturating_mul(2));
        let row = |index: u16| Rect {
            x: text_x,
            y: body.y.saturating_add(index),
            width: text_width,
            height: 1,
        };
        if body.height > 1 {
            let (input_rows, caret) = state.prompt_layout(text_width as usize);
            let visible = body.height.saturating_sub(3) as usize;
            let start = state.prompt_drag_top().unwrap_or_else(|| {
                caret
                    .0
                    .saturating_sub(visible.saturating_sub(1))
                    .min(input_rows.len().saturating_sub(visible))
            });
            state.observe_prompt_paint(
                frame.area(),
                Rect {
                    height: body.height.saturating_sub(3),
                    ..row(1)
                },
                start,
                &input_rows,
            );
            let input_lines: Vec<_> = input_rows
                .into_iter()
                .map(|row| {
                    crate::styled::Line::new(
                        row.spans
                            .into_iter()
                            .zip(row.chip_spans)
                            .map(|((text, selected, mentioned), chip)| {
                                crate::styled::Span::styled(
                                    text,
                                    if chip {
                                        let style = Style::default()
                                            .fg(theme.background())
                                            .bg(theme.warning())
                                            .add_modifier(Modifier::BOLD);
                                        if selected {
                                            style.add_modifier(Modifier::REVERSED)
                                        } else {
                                            style
                                        }
                                    } else if selected {
                                        Style::default()
                                            .fg(input_fg)
                                            .add_modifier(Modifier::REVERSED)
                                    } else if mentioned {
                                        // `generateSyntax`: extmark.file uses
                                        // text.feedback.warning.base + bold.
                                        Style::default()
                                            .fg(theme.warning())
                                            .add_modifier(Modifier::BOLD)
                                    } else {
                                        Style::default().fg(input_fg)
                                    },
                                )
                            })
                            .collect(),
                    )
                })
                .collect();
            frame.render_widget(
                Paragraph::new(
                    crate::styled::Lines::from(input_lines[start..].to_vec()).into_text(),
                )
                .style(Style::default().bg(prompt_bg)),
                Rect {
                    height: body.height.saturating_sub(3),
                    ..row(1)
                },
            );
            if state.home && state.input().is_empty() && visible > 0 && text_width > 0 {
                // `routes/home.tsx:19-23` + `component/prompt/index.tsx:1583-1595`.
                let hint = if state.prompt_shell_mode() {
                    state.prompt_shell_example().map_or_else(
                        || "Run a command…".into(),
                        |example| format!("Run a command… \"{example}\""),
                    )
                } else {
                    format!("Ask anything… \"{}\"", state.home_example)
                };
                let hint = clip_placeholder(&hint, text_width as usize);
                let hint_rect = Rect {
                    width: UnicodeWidthStr::width(hint) as u16,
                    ..row(1)
                };
                frame.render_widget(
                    Block::default()
                        .style(Style::default().fg(Color::Rgb(255, 255, 255)).bg(prompt_bg)),
                    row(1),
                );
                frame.render_widget(
                    Paragraph::new(hint)
                        .style(Style::default().fg(theme.text_muted()).bg(prompt_bg)),
                    hint_rect,
                );
            }
            if visible > 0
                && text_width > 0
                && !state.terminal_focused()
                && *state.panel() == crate::app::TuiPanel::None
                && caret.0 >= start
                && caret.0 < start + visible
            {
                frame.set_cursor_position((
                    text_x + (caret.1 as u16).min(text_width - 1),
                    body.y + 1 + caret.0.saturating_sub(start) as u16,
                ));
            }
        }
        if body.height > 3 {
            let metadata = row(body.height - 1);
            let upstream_limit =
                terminal_width.saturating_sub(if terminal_width < 44 { 9 } else { 13 });
            if let Some(line) = metadata_line(
                state,
                theme,
                metadata.width.min(upstream_limit),
                terminal_width,
            ) {
                let text_width = (line.width() as u16).min(metadata.width);
                frame.render_widget(
                    Block::default()
                        .style(Style::default().fg(Color::Rgb(255, 255, 255)).bg(prompt_bg)),
                    metadata,
                );
                frame.render_widget(
                    Paragraph::new(line).style(Style::default().bg(prompt_bg)),
                    Rect {
                        width: text_width,
                        ..metadata
                    },
                );
            }
        }
    }
    if underline.height > 0 && underline.width > 0 {
        let mut spans = vec![Span::styled("╹", border_style)];
        if underline.width > 1 {
            spans.push(Span::styled(
                "▀".repeat(underline.width.saturating_sub(1) as usize),
                Style::default().fg(prompt_bg),
            ));
        }
        frame.render_widget(Paragraph::new(Line::from(spans)), underline);
    }
}

/// A clipped placeholder must never leave a partial extended grapheme at the edge.
fn clip_placeholder(text: &str, width: usize) -> &str {
    let mut used = 0;
    let mut end = 0;
    for (offset, grapheme) in text.grapheme_indices(true) {
        let cells = UnicodeWidthStr::width(grapheme);
        if used + cells > width {
            break;
        }
        used += cells;
        end = offset + grapheme.len();
    }
    &text[..end]
}

/// Prompt metadata candidates (`component/prompt/metadata.tsx:101-146`) fit
/// the painted text rectangle; the 44-column breakpoint uses terminal width.
fn metadata_line(
    state: &TuiState,
    theme: &Theme,
    width: u16,
    terminal_width: u16,
) -> Option<Line<'static>> {
    if state.prompt_shell_mode() {
        return Some(Line::from(vec![Span::styled(
            "Shell",
            Style::default().fg(if state.leader_pending() {
                theme.border()
            } else {
                theme
                    .color("text.action.primary.$selected")
                    .unwrap_or(theme.text())
            }),
        )]));
    }
    let agent = layout::shows_agent_metadata(terminal_width)
        .then(|| state.composer_agent())
        .flatten();
    let agent_label = agent.map(crate::messages::Locale::titlecase);
    let display_agent = agent_label.as_deref();
    // An unresolved first catalog is not a retired model. Keep known labels
    // visible during refresh, but wait for discovery before showing a failure.
    let pending_model = state
        .chrome
        .provider
        .as_ref()
        .is_some_and(|provider| provider.status == oc_core::queries::ProviderStatus::Pending)
        && state
            .picker
            .as_ref()
            .is_none_or(|picker| picker.selection().is_none());
    let model = (!pending_model)
        .then(|| state.active_model_label())
        .flatten();
    let provider = (layout::shows_agent_metadata(terminal_width) && !pending_model)
        .then(|| state.active_provider())
        .flatten()
        .unwrap_or_default();
    let variant = model.as_ref().and_then(|(_, variant)| variant.clone());
    if agent.is_none() && model.is_none() {
        return None;
    }
    let auto = layout::shows_agent_metadata(terminal_width)
        && state.auto_accept == oc_core::queries::AutoAcceptState::Enabled;
    let mut model_label = model
        .as_ref()
        .map_or("", |(name, _)| name.as_str())
        .to_string();
    let short_provider = provider.rsplit(" / ").next().unwrap_or(provider);
    let fits = |auto, provider: &str| {
        let mut parts = Vec::new();
        if let Some(agent) = display_agent.filter(|agent| !agent.is_empty()) {
            parts.push(agent);
        }
        if auto {
            parts.push("auto");
        }
        if !model_label.is_empty() {
            if agent.is_some() {
                parts.push("·");
            }
            parts.push(model_label.as_str());
        }
        if !provider.is_empty() {
            parts.push(provider);
        }
        if let Some(variant) = variant.as_deref().filter(|variant| !variant.is_empty()) {
            parts.extend(["·", variant]);
        }
        UnicodeWidthStr::width(parts.join(" ").as_str()) <= width as usize
    };
    let (show_auto, provider) = [
        (auto, provider),
        (false, provider),
        (false, short_provider),
        (false, ""),
    ]
    .into_iter()
    .find(|(auto, provider)| fits(*auto, provider))
    .unwrap_or_else(|| {
        // `Locale.truncateWidth`, including the upstream minimum of nine
        // cells and trimming whitespace just before the ellipsis.
        let prefix = display_agent.map_or(0, |agent| UnicodeWidthStr::width(agent) + 3);
        let suffix = variant
            .as_ref()
            .map_or(0, |variant| UnicodeWidthStr::width(variant.as_str()) + 3);
        let available = (width as usize).saturating_sub(prefix + suffix).max(9);
        if UnicodeWidthStr::width(model_label.as_str()) > available {
            let mut used = 0;
            let mut end = 0;
            for (offset, grapheme) in model_label.grapheme_indices(true) {
                let cells = UnicodeWidthStr::width(grapheme);
                if used + cells > available - 1 {
                    break;
                }
                used += cells;
                end = offset + grapheme.len();
            }
            model_label = format!("{}…", model_label[..end].trim_end());
        }
        (false, "")
    });
    let muted = Style::default().fg(theme.text_muted());
    let text = Style::default().fg(if state.leader_pending() {
        theme.text_muted()
    } else {
        theme.text()
    });
    let gap = Style::default().fg(Color::Rgb(255, 255, 255));
    let mut spans: Vec<Span<'static>> = Vec::new();
    if let Some(agent) = agent {
        spans.push(Span::styled(
            agent_label.clone().unwrap_or_default(),
            Style::default().fg(if state.leader_pending() {
                theme.border()
            } else {
                state.agent_color(Some(agent))
            }),
        ));
    }
    if show_auto {
        if !spans.is_empty() {
            spans.push(Span::styled(" ", gap));
        }
        spans.push(Span::styled("auto", muted));
    }
    if model.is_some() {
        if agent.is_some() {
            spans.push(Span::styled(" ", gap));
            spans.push(Span::styled("·", muted));
            spans.push(Span::styled(" ", gap));
        }
        spans.push(Span::styled(model_label, text));
    }
    if !provider.is_empty() {
        spans.push(Span::styled(" ", gap));
        spans.push(Span::styled(provider.to_string(), muted));
    }
    if let Some(variant) = variant {
        spans.push(Span::styled(" ", gap));
        spans.push(Span::styled("·", muted));
        spans.push(Span::styled(" ", gap));
        spans.push(Span::styled(
            variant,
            Style::default()
                .fg(theme.warning())
                .add_modifier(Modifier::BOLD),
        ));
    }
    Some(Line::from(spans))
}

/// Prompt footer row: left slot then right-aligned shortcuts
/// (`component/prompt/index.tsx:1886-1973`, `feature-plugins/prompt/footer.tsx:53-104`).
fn render_footer(
    frame: &mut Frame<'_>,
    state: &TuiState,
    theme: &Theme,
    area: Rect,
    terminal_width: u16,
) {
    if area.height == 0 || area.width == 0 {
        return;
    }
    let (mut line, live, location) = footer_projection(state, theme, area.width, terminal_width);
    if let Some(location) = location {
        let rect = Rect::new(area.x, area.y, location.width() as u16, 1);
        let rows = state.paint_text(
            crate::app::text_selection::TextSource::Location,
            frame.area(),
            vec![(rect, selection_line(location, area.width))],
        );
        if let Some((_, highlighted)) = rows.into_iter().next() {
            line.spans.splice(..1, highlighted.into_ratatui().spans);
        }
    }
    if let Some(live) = live
        .filter(|_| !state.composer_open())
        .map(|range| range.start..range.end.min(area.width as usize))
        .filter(|range| !range.is_empty())
    {
        let hit = Rect::new(area.x + live.start as u16, area.y, live.len() as u16, 1);
        let mut visible = [hit, Rect::default()];
        if let Some(toast) = toast_rect(state, frame.area())
            && !toast.intersection(hit).is_empty()
        {
            // A toast is painted later and may split this one-row target.
            // Retain only the (at most two) genuinely visible fragments.
            visible[0].width = toast.x.saturating_sub(hit.x).min(hit.width);
            let right = hit.x.max(toast.right());
            visible[1] = Rect::new(right, hit.y, hit.right().saturating_sub(right), 1);
        }
        if visible.iter().any(|rect| !rect.is_empty()) {
            state.shells.footer_hit.set(Some((frame.area(), visible)));
        }
        if state.mouse_position().is_some_and(|(x, y, painted)| {
            painted == frame.area() && visible.iter().any(|rect| rect.contains((x, y).into()))
        }) {
            let mut x = 0;
            for span in &mut line.spans {
                if x >= live.start && x < live.end {
                    span.style = span.style.fg(theme.text());
                }
                x += span.width();
            }
        }
    }
    frame.render_widget(Paragraph::new(line), area);
}

fn live_shell_shortcut(state: &TuiState) -> Option<String> {
    let key = state
        .live_shell_binding()
        .split(',')
        .find(|key| state.live_shell_shortcut_available(key))
        .unwrap_or_default()
        .trim();
    (!key.is_empty()).then(|| match key {
        "down" => "↓".into(),
        "up" => "↑".into(),
        "left" => "←".into(),
        "right" => "→".into(),
        _ => key.into(),
    })
}

fn live_shell_spans(state: &TuiState, theme: &Theme) -> Option<Vec<Span<'static>>> {
    let count = state.running_shell_count();
    if count == 0 {
        return None;
    }
    let mut spans = Vec::new();
    if let Some(key) = live_shell_shortcut(state) {
        spans.push(Span::styled(
            format!("{key} "),
            Style::default().fg(theme.text()),
        ));
    }
    spans.push(Span::styled(
        format!("{count} shell{}", if count == 1 { "" } else { "s" }),
        Style::default().fg(theme.text_muted()),
    ));
    Some(spans)
}

/// Keep the shrinkable left footer slot within its cell budget without
/// splitting a styled span's last visible grapheme.
fn clip_footer_spans(spans: Vec<Span<'static>>, width: usize) -> Vec<Span<'static>> {
    let mut remaining = width;
    let mut clipped = Vec::new();
    for span in spans {
        if remaining == 0 {
            break;
        }
        if span.width() <= remaining {
            remaining -= span.width();
            clipped.push(span);
            continue;
        }
        let mut end = 0;
        for (start, grapheme) in span.content.grapheme_indices(true) {
            let cells = UnicodeWidthStr::width(grapheme);
            if cells > remaining {
                break;
            }
            remaining -= cells;
            end = start + grapheme.len();
        }
        if end > 0 {
            clipped.push(Span::styled(span.content[..end].to_string(), span.style));
        }
        break;
    }
    clipped
}

#[cfg(test)]
fn footer_line(
    state: &TuiState,
    theme: &Theme,
    layout_width: u16,
    terminal_width: u16,
) -> Line<'static> {
    footer_projection(state, theme, layout_width, terminal_width).0
}

fn footer_projection(
    state: &TuiState,
    theme: &Theme,
    layout_width: u16,
    terminal_width: u16,
) -> (
    Line<'static>,
    Option<std::ops::Range<usize>>,
    Option<Line<'static>>,
) {
    let muted = Style::default().fg(theme.text_muted());
    let shell_mode = state.prompt_shell_mode();
    let live = (!shell_mode)
        .then(|| live_shell_spans(state, theme))
        .flatten();
    let has_live = live.is_some();
    let mut live_width = live
        .as_ref()
        .map(|spans| spans.iter().map(Span::width).sum::<usize>());
    let mut hints = live.unwrap_or_default();
    if shell_mode {
        // PromptFooter's Shell branch replaces normal usage/navigation hints.
        hints.extend([
            Span::styled("esc ", Style::default().fg(theme.text())),
            Span::styled(
                if terminal_width < 44 {
                    "shell"
                } else {
                    "exit shell mode"
                },
                muted,
            ),
        ]);
    }
    let commands_binding = state
        .chrome
        .command_palette_shortcut
        .as_deref()
        .unwrap_or(COMMANDS_HINT.0)
        .split(',')
        .next()
        .unwrap_or_default()
        .trim();
    let commands_visible;
    if shell_mode {
        commands_visible = false;
    } else if let Some((tokens, limit)) = state.context_usage() {
        let percent = limit
            .map(|l| format!(" ({}%)", (tokens as f64 / l as f64 * 100.0).round() as u64))
            .unwrap_or_default();
        let tokens = if tokens >= 1000 {
            format!("{:.1}K", tokens as f64 / 1000.0)
        } else {
            tokens.to_string()
        };
        let usage = format!("{tokens}{percent}");
        // PromptFooter's usage-aware layout reserves space for Location.
        let available = terminal_width.saturating_sub(8) as usize;
        let available = available.saturating_sub(28.min(available / 2));
        if text_width(&usage) <= available {
            if has_live {
                hints.push(Span::styled(" · ", muted));
            }
            hints.push(Span::styled(usage.clone(), muted));
        }
        commands_visible =
            text_width(&usage) + 4 + text_width(commands_binding) + text_width(COMMANDS_HINT.1)
                <= available;
    } else {
        commands_visible = layout::shows_prompt_hints(terminal_width);
        if commands_visible && !has_live {
            hints.push(Span::styled(
                format!("{} ", AGENTS_HINT.0),
                Style::default().fg(theme.text()),
            ));
            hints.push(Span::styled(AGENTS_HINT.1, muted));
        }
    }
    if commands_visible && !commands_binding.is_empty() {
        hints.extend([
            Span::raw("  "),
            Span::styled(
                format!("{commands_binding} "),
                Style::default().fg(theme.text()),
            ),
            Span::styled(COMMANDS_HINT.1, muted),
        ]);
    }
    let service_start = hints.len();
    let issues = state.service_issue_count();
    if issues > 0 {
        if !hints.is_empty() {
            hints.push(Span::raw("  "));
        }
        hints.push(Span::styled(
            format!("{issues} issue{}", if issues == 1 { "" } else { "s" }),
            Style::default().fg(theme.warning()),
        ));
    }
    let pending = state.service_pending_count();
    if pending > 0 {
        if !hints.is_empty() {
            hints.push(Span::raw("  "));
        }
        hints.push(Span::styled(format!("{pending} pending"), muted));
    }
    let mut hints = Line::from(hints);
    let hints_visible = !hints.spans.is_empty();
    let mut left_width =
        (layout_width as usize).saturating_sub(hints.width() + usize::from(hints_visible) * 2);
    let mut spans: Vec<Span<'static>> = Vec::new();
    let mut location_line = None;
    if let Some(notice) = state.retry_notice() {
        spans.push(Span::styled(notice, Style::default().fg(theme.warning())));
    } else if state.status() == &TuiStatus::Streaming {
        spans.push(Span::raw(" ")); // prompt/index.tsx:1887 marginLeft=1
        if state.chrome.animations == Some(false) {
            spans.push(Span::styled("[⋯]", muted));
        } else {
            let color = state
                .active_agent()
                .map_or(theme.border(), |agent| state.agent_color(Some(agent)));
            spans.extend(crate::scanner::spans(
                state.scanner_frame(),
                color,
                theme.background(),
            ));
        }
        spans.push(Span::raw(" ")); // running row gap=1
        let (key, label) = ESC_INTERRUPT;
        if state.interrupt_armed() {
            // The pinned prompt uses warning for both spans while armed; its
            // 220ms flash is a separate time-dependent color transition.
            spans.push(Span::styled(key, Style::default().fg(theme.warning())));
            spans.push(Span::styled(
                format!("again to {label}"),
                Style::default().fg(theme.warning()),
            ));
        } else {
            spans.push(Span::styled(key, Style::default().fg(theme.text())));
            spans.push(Span::styled(label, Style::default().fg(theme.text_muted())));
        }
    } else if let Some(notice) = state.dcp.notice() {
        spans.push(Span::styled(
            notice.to_string(),
            Style::default().fg(theme.info()),
        ));
    } else if let Some(location) = &state.chrome.location {
        spans.push(Span::styled(compact_path(location, left_width), muted));
        location_line = Some(Line::from(spans.clone()));
    }
    if hints.spans.len() > service_start
        && (state.status() == &TuiStatus::Streaming || state.retry_notice().is_some())
        && spans.iter().map(Span::width).sum::<usize>() + hints.width() + 2 > layout_width as usize
    {
        // Ancillary navigation/usage hints may yield to current service status,
        // but status must never hide the foreground interrupt/retry feedback.
        let mut service_hints = hints.spans.split_off(service_start);
        if service_start > 0 {
            service_hints.remove(0); // the owned separator from preceding hints
        }
        hints = Line::from(service_hints);
        live_width = None;
        left_width = (layout_width as usize).saturating_sub(hints.width() + 2);
    }
    if state.status() == &TuiStatus::Streaming {
        // In prompt/index.tsx the running slot has flexShrink and minWidth=0;
        // the shortcuts keep their width when the row is narrow.
        spans = clip_footer_spans(spans, left_width);
    }
    let mut line = Line::from(spans);
    // The hints breakpoint reads the terminal width, the alignment the row
    // width (`feature-plugins/prompt/footer.tsx:53`).
    if !hints_visible {
        return (line, None, location_line);
    }
    let gap = layout_width
        .saturating_sub(line.width() as u16)
        .saturating_sub(hints.width() as u16);
    if gap > 0 {
        line.spans.push(Span::raw(" ".repeat(gap as usize)));
    }
    let live = live_width.map(|width| line.width()..line.width() + width);
    line.spans.extend(hints.spans);
    (line, live, location_line)
}

/// Height-1 devtools bar (`component/devtools-bar.tsx:232-445`), background
/// `decrease(background.base)`.
fn render_devtools(frame: &mut Frame<'_>, theme: &Theme, area: Rect) {
    if area.height == 0 || area.width == 0 {
        return;
    }
    let bar_bg = theme.decrease(theme.background());
    let muted = Style::default().fg(theme.text_muted());
    let line = Line::from(vec![
        // Informational native diagnostics, not inert upstream action labels.
        Span::styled("  Native runtime ", muted),
        // `statusIcon(runtimeStatus(no samples))` is the normal `○` (`:294-340,581-586`).
        Span::styled(" ○ UI ", muted),
    ]);
    frame.render_widget(
        Paragraph::new(line).style(Style::default().bg(bar_bg)),
        area,
    );
}

/// Upstream toast surface for transient notes (`ui/toast.tsx:48-90`):
/// absolute top-right, content-sized up to `min(60,width-6)`, side borders
/// in the variant color, raised-high interior with 2/2/1/1 padding.
/// The titleless row adds two cells before the muted close glyph (`:71-79`).
pub(crate) fn toast_rect(state: &TuiState, area: Rect) -> Option<Rect> {
    let message = state.note()?;
    let max_width = TOAST_MAX_WIDTH.min(area.width.saturating_sub(6));
    if max_width < 11 || area.height < 4 {
        return None;
    }
    // Side borders + 2/2 padding + 2-cell gap + one close glyph.
    let max_text_width = max_width - 9;
    let lines = wrap_text(message, max_text_width as usize);
    let content_width = lines.iter().map(|line| text_width(line)).max().unwrap_or(0);
    // A wide grapheme can exceed a one-cell wrap budget on tiny terminals.
    let width = (content_width as u16).saturating_add(9).min(max_width);
    let x = area
        .x
        .saturating_add(area.width.saturating_sub(TOAST_RIGHT_MARGIN + width));
    let y = area.y.saturating_add(1);
    let height = (lines.len() as u16)
        .saturating_add(2)
        .min(area.height.saturating_sub(1));
    Some(Rect::new(x, y, width, height))
}

pub(crate) fn text_toast_rect(state: &TuiState, area: Rect) -> Option<Rect> {
    toast_rect(state, area).or_else(|| {
        (state.note().is_some() && !area.is_empty())
            .then(|| Rect::new(area.x, area.bottom() - 1, area.width, 1))
    })
}

fn render_toast(frame: &mut Frame<'_>, state: &TuiState, theme: &Theme, area: Rect) {
    let Some(rect) = toast_rect(state, area) else {
        // At tiny widths there is no room for both text and close affordance.
        if let Some(message) = state.note()
            && area.width > 0
            && area.height > 0
        {
            frame.render_widget(
                Paragraph::new(clip_placeholder(message, area.width as usize))
                    .style(Style::default().fg(theme.warning()).bg(theme.background())),
                Rect::new(area.x, area.bottom() - 1, area.width, 1),
            );
        }
        return;
    };
    let message = state.note().expect("toast rect requires note");
    let color = match state.note_variant().expect("toast rect requires variant") {
        NoteVariant::Info => theme.info(),
        NoteVariant::Success => theme.success(),
        NoteVariant::Warning => theme.warning(),
        NoteVariant::Error => theme.error(),
    };
    let block = Block::default()
        .borders(Borders::LEFT | Borders::RIGHT)
        .padding(Padding::new(2, 2, 1, 1))
        .border_set(border::Set {
            vertical_left: "┃",
            vertical_right: "┃",
            ..border::PLAIN
        })
        // Preserve the background under each border, but not underlay text
        // modifiers (a long bold sidebar title can lie beneath this toast).
        .border_style(Style::default().fg(color).remove_modifier(Modifier::all()));
    let text_width = rect.width.saturating_sub(9);
    let wrapped: Vec<Line<'static>> = wrap_text(message, text_width as usize)
        .into_iter()
        .map(Line::from)
        .collect();
    frame.render_widget(block, rect);
    // Interior surface (inside the side borders, padding included), upstream
    // `background.raised.high` (`ui/toast.tsx:64-70`).
    let interior = Rect::new(
        rect.x.saturating_add(1),
        rect.y,
        rect.width.saturating_sub(2),
        rect.height,
    );
    frame.render_widget(Clear, interior);
    // OpenTUI blank canvas cells use truecolor white, including toast padding.
    frame.render_widget(
        Block::default().style(
            Style::default()
                .fg(Color::Rgb(255, 255, 255))
                .bg(theme.background_raised_high()),
        ),
        interior,
    );
    frame.render_widget(
        Paragraph::new(wrapped).style(Style::default().fg(theme.text())),
        Rect::new(
            rect.x.saturating_add(3),
            rect.y.saturating_add(1),
            text_width,
            rect.height.saturating_sub(2),
        ),
    );
    frame.render_widget(
        Paragraph::new("x").style(Style::default().fg(theme.text_muted())),
        Rect::new(rect.right().saturating_sub(4), rect.y + 1, 1, 1),
    );
}

/// Greedy word wrap at `width` display cells, upstream toast `wrapMode="word"`
/// (`ui/toast.tsx:75`). Words longer than the width are split so no bounded
/// notice is silently dropped; returns at least one (possibly empty) line.
fn wrap_text(text: &str, width: usize) -> Vec<String> {
    wrap_text_with_breaks(text, width)
        .into_iter()
        .map(|(line, _)| line)
        .collect()
}

/// Whether the next row starts after a source-space rather than a hard word split.
fn wrap_text_with_breaks(text: &str, width: usize) -> Vec<(String, bool)> {
    if width == 0 {
        return vec![(String::new(), false)];
    }
    let mut lines: Vec<(String, bool)> = Vec::new();
    let mut current = String::new();
    let mut current_width = 0usize;
    for word in text.split(' ') {
        let separator = usize::from(!current.is_empty());
        let word_width = text_width(word);
        if current_width + separator + word_width <= width {
            if separator == 1 {
                current.push(' ');
                current_width += 1;
            }
            current.push_str(word);
            current_width += word_width;
            continue;
        }
        if !current.is_empty() {
            lines.push((std::mem::take(&mut current), true));
        }
        let mut chunk = String::new();
        let mut chunk_width = 0usize;
        for ch in word.chars() {
            let char_width = text_width(&ch.to_string());
            if chunk_width + char_width > width && !chunk.is_empty() {
                lines.push((std::mem::take(&mut chunk), false));
                chunk_width = 0;
            }
            chunk.push(ch);
            chunk_width += char_width;
        }
        current = chunk;
        current_width = chunk_width;
    }
    if !current.is_empty() || lines.is_empty() {
        lines.push((current, false));
    }
    lines
}

/// Sidebar titles also wrap after a hyphen. Only whitespace wraps carry a
/// styled separator cell into the preceding row.
fn wrap_sidebar_title(text: &str, width: usize) -> Vec<(String, bool)> {
    if width == 0 {
        return vec![(String::new(), false)];
    }
    let mut lines = Vec::new();
    let mut current = String::new();
    let mut current_width = 0;
    for word in text.split(' ') {
        let mut pieces = Vec::new();
        let mut start = 0;
        for (offset, grapheme) in word.grapheme_indices(true) {
            if grapheme == "-" {
                let end = offset + grapheme.len();
                pieces.push(&word[start..end]);
                start = end;
            }
        }
        if start < word.len() || pieces.is_empty() {
            pieces.push(&word[start..]);
        }
        for (index, piece) in pieces.into_iter().enumerate() {
            let separated_by_space = index == 0 && !current.is_empty();
            let separator = usize::from(separated_by_space);
            let piece_width = text_width(piece);
            if current_width + separator + piece_width <= width {
                if separated_by_space {
                    current.push(' ');
                    current_width += 1;
                }
                current.push_str(piece);
                current_width += piece_width;
                continue;
            }
            if !current.is_empty() {
                lines.push((std::mem::take(&mut current), separated_by_space));
                current_width = 0;
            }
            for grapheme in piece.graphemes(true) {
                let grapheme_width = text_width(grapheme);
                if current_width + grapheme_width > width && !current.is_empty() {
                    lines.push((std::mem::take(&mut current), false));
                    current_width = 0;
                }
                current.push_str(grapheme);
                current_width += grapheme_width;
            }
        }
    }
    if !current.is_empty() || lines.is_empty() {
        lines.push((current, false));
    }
    lines
}

fn text_width(text: &str) -> usize {
    Line::from(text).width()
}

#[cfg(test)]
mod tests;
