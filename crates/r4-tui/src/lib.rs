//! Interactive terminal menu UI (zero external dependencies) for Ro0t_CLI.

use std::io::{self, BufRead, Write};

const WELCOME_RIGHT_COLUMN: usize = 38;
const QUICK_COMMAND_WIDTH: usize = 39;
const ANSI_CYAN: &str = "36";
const ANSI_BOLD_CYAN: &str = "1;36";
const ANSI_BOLD: &str = "1";
const ANSI_DIM: &str = "2";

const WELCOME_ICON: [&str; 11] = [
    "  ╔══════════════════════════╗",
    "  ║  ●  ●  ●                 ║",
    "  ║  ╭────────────────────╮  ║",
    "  ║  │                    │  ║",
    "  ║  │         >_         │  ║",
    "  ║  │                    │  ║",
    "  ║  ╰────────────────────╯  ║",
    "  ╚════════════╤═════════════╝",
    "               │",
    "          ╔════╧═════╗",
    "          ╚══════════╝",
];

const WELCOME_FEATURES: [&str; 5] = [
    "Diagnostic & interfaces locales",
    "Scan TCP / UDP (loopback)",
    "Services, OS & évaluation défensive",
    "Historique, rapports & assistant IA",
    "Menu interactif (tui)",
];

const QUICK_COMMANDS: [(&str, &str); 4] = [
    ("ro0t tui", "Menu interactif"),
    ("ro0t scan --target 127.0.0.1 --yes", "Scan TCP loopback"),
    ("ro0t doctor", "Diagnostic système"),
    ("ro0t --help", "Aide complète"),
];

fn paint(enabled: bool, code: &str, text: &str) -> String {
    if enabled {
        format!("\x1b[{code}m{text}\x1b[0m")
    } else {
        text.to_string()
    }
}

fn push_welcome_row(output: &mut String, color: bool, icon: &str, right: Option<&str>) {
    match right {
        Some(right) => {
            let padded = format!("{icon:<WELCOME_RIGHT_COLUMN$}");
            output.push_str(&paint(color, ANSI_CYAN, &padded));
            output.push_str(right);
        }
        None => output.push_str(&paint(color, ANSI_CYAN, icon)),
    }
    output.push('\n');
}

fn style_quick_command(command: &str, color: bool) -> String {
    let mut parts = command.splitn(2, ' ');
    let binary = parts.next().unwrap_or(command);
    match parts.next() {
        Some(arguments) if !arguments.is_empty() => {
            format!(
                "{} {}",
                paint(color, ANSI_BOLD_CYAN, binary),
                paint(color, ANSI_BOLD, arguments)
            )
        }
        _ => paint(color, ANSI_BOLD_CYAN, binary),
    }
}

/// Render the branded startup screen shown when `ro0t` is launched without arguments.
///
/// `color` enables ANSI styling; callers should only enable it for interactive
/// terminals that support colors. The plain variant stays aligned and readable.
pub fn render_welcome(version: &str, color: bool) -> String {
    let brand = "Ro0t_h4ck";
    let tagline = "RUST · LOOPBACK-ONLY · DÉFENSIF";
    let cli = format!(
        "{} {}",
        paint(color, ANSI_BOLD_CYAN, ">"),
        paint(color, ANSI_BOLD, "CLI")
    );
    let brand_line = paint(color, ANSI_BOLD, brand);
    let tagline_line = paint(color, ANSI_DIM, tagline);
    let feature_lines: Vec<String> = WELCOME_FEATURES
        .iter()
        .map(|feature| format!("{} {feature}", paint(color, ANSI_BOLD_CYAN, ">")))
        .collect();

    let right_rows: [Option<&str>; 11] = [
        Some(&cli),
        None,
        Some(&brand_line),
        Some(&tagline_line),
        None,
        Some(&feature_lines[0]),
        Some(&feature_lines[1]),
        Some(&feature_lines[2]),
        Some(&feature_lines[3]),
        Some(&feature_lines[4]),
        None,
    ];

    let mut output = String::from("\n");
    for (icon, right) in WELCOME_ICON.iter().zip(right_rows) {
        push_welcome_row(&mut output, color, icon, right);
    }

    output.push('\n');
    output.push_str(&format!(
        "  {} {}\n",
        paint(color, ANSI_BOLD_CYAN, ">"),
        paint(color, ANSI_BOLD, "Commandes rapides")
    ));
    for (command, description) in QUICK_COMMANDS {
        let padding = " ".repeat(QUICK_COMMAND_WIDTH.saturating_sub(command.len()));
        output.push_str(&format!(
            "    {}{padding}{}\n",
            style_quick_command(command, color),
            paint(color, ANSI_DIM, description)
        ));
    }
    output.push('\n');
    output.push_str(&format!(
        "  {}\n\n",
        paint(
            color,
            ANSI_DIM,
            &format!("{brand} v{version} · sondes actives limitées à localhost")
        )
    ));
    output
}

/// Actions selectable from the interactive terminal dashboard.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum MenuAction {
    Interfaces,
    ScanTcp,
    ScanUdp,
    Assess,
    History,
    ResultsOrAnalyze,
    ExportReport,
    Settings,
    Doctor,
    AiStatus,
    Exit,
}

/// One displayed menu entry.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct MenuItem {
    pub key: &'static str,
    pub label: &'static str,
    pub action: MenuAction,
}

/// Default entries shown in the interactive terminal dashboard.
pub const MENU_ITEMS: &[MenuItem] = &[
    MenuItem {
        key: "1",
        label: "Interfaces locales (passif)",
        action: MenuAction::Interfaces,
    },
    MenuItem {
        key: "2",
        label: "Scan TCP loopback",
        action: MenuAction::ScanTcp,
    },
    MenuItem {
        key: "3",
        label: "Scan UDP loopback",
        action: MenuAction::ScanUdp,
    },
    MenuItem {
        key: "4",
        label: "Évaluation défensive loopback (assess)",
        action: MenuAction::Assess,
    },
    MenuItem {
        key: "5",
        label: "Historique des scans",
        action: MenuAction::History,
    },
    MenuItem {
        key: "6",
        label: "Consulter et analyser un scan",
        action: MenuAction::ResultsOrAnalyze,
    },
    MenuItem {
        key: "7",
        label: "Exporter un rapport (JSON / HTML / TXT)",
        action: MenuAction::ExportReport,
    },
    MenuItem {
        key: "8",
        label: "Paramètres (settings)",
        action: MenuAction::Settings,
    },
    MenuItem {
        key: "9",
        label: "Diagnostic système (doctor)",
        action: MenuAction::Doctor,
    },
    MenuItem {
        key: "10",
        label: "Statut IA (NVIDIA)",
        action: MenuAction::AiStatus,
    },
    MenuItem {
        key: "0",
        label: "Quitter",
        action: MenuAction::Exit,
    },
];

/// Render the dashboard header and numbered menu as plain text (safe for all terminals).
pub fn render_dashboard(ai_status_label: &str) -> String {
    let mut output = String::new();
    output.push_str("┌──────────────────────────────────────────────────────────┐\n");
    output.push_str("│                         RO0T_CLI                         │\n");
    output.push_str("│         RUST NETWORK SCANNER (LOOPBACK-ONLY)             │\n");
    output.push_str("├──────────────────────────────────────────────────────────┤\n");
    for item in MENU_ITEMS {
        if item.action == MenuAction::Exit {
            output.push_str("│                                                          │\n");
        }
        let line = format!("  [{}] {}", item.key, item.label);
        output.push_str(&format!("│{line:<58}│\n"));
    }
    output.push_str("├──────────────────────────────────────────────────────────┤\n");
    let engine = "  Engine  : Rust Native (active probes: loopback only)";
    let storage = "  Storage : SQLite";
    let ai_line = format!("  AI      : NVIDIA ({ai_status_label})");
    output.push_str(&format!("│{engine:<58}│\n"));
    output.push_str(&format!("│{storage:<58}│\n"));
    output.push_str(&format!("│{ai_line:<58}│\n"));
    output.push_str("└──────────────────────────────────────────────────────────┘\n");
    output
}

/// Parse one user menu input into a [`MenuAction`].
pub fn parse_choice(input: &str) -> Option<MenuAction> {
    let trimmed = input.trim().to_ascii_lowercase();
    if matches!(trimmed.as_str(), "q" | "quit" | "exit") {
        return Some(MenuAction::Exit);
    }
    MENU_ITEMS
        .iter()
        .find(|item| item.key == trimmed)
        .map(|item| item.action)
}

/// Prompt the user for one menu action using the given reader and writer.
pub fn prompt_menu(
    reader: &mut impl BufRead,
    writer: &mut impl Write,
    ai_status_label: &str,
) -> io::Result<Option<MenuAction>> {
    writer.write_all(render_dashboard(ai_status_label).as_bytes())?;
    writer.write_all(b"Choix [0-10] : ")?;
    writer.flush()?;

    let mut line = String::new();
    let bytes = reader.read_line(&mut line)?;
    if bytes == 0 {
        return Ok(Some(MenuAction::Exit));
    }
    Ok(parse_choice(&line))
}

#[cfg(test)]
mod tests {
    use super::*;
    use std::io::Cursor;

    #[test]
    fn renders_dashboard_with_real_capabilities_only() {
        let screen = render_dashboard("non configurée");
        assert!(screen.contains("RO0T_CLI"));
        assert!(screen.contains("LOOPBACK-ONLY"));
        assert!(screen.contains("[1] Interfaces locales"));
        assert!(screen.contains("[10] Statut IA (NVIDIA)"));
        assert!(screen.contains("[0] Quitter"));
        assert!(screen.contains("NVIDIA (non configurée)"));
    }

    #[test]
    fn parses_numeric_and_exit_choices() {
        assert_eq!(parse_choice("1"), Some(MenuAction::Interfaces));
        assert_eq!(parse_choice(" 10\n"), Some(MenuAction::AiStatus));
        assert_eq!(parse_choice("0"), Some(MenuAction::Exit));
        assert_eq!(parse_choice("q"), Some(MenuAction::Exit));
        assert_eq!(parse_choice("99"), None);
    }

    #[test]
    fn prompt_returns_exit_on_eof() {
        let mut input = Cursor::new(Vec::<u8>::new());
        let mut output = Vec::<u8>::new();
        assert_eq!(
            prompt_menu(&mut input, &mut output, "désactivée").unwrap(),
            Some(MenuAction::Exit)
        );
    }

    fn strip_ansi(text: &str) -> String {
        let mut output = String::new();
        let mut chars = text.chars();
        while let Some(ch) = chars.next() {
            if ch == '\x1b' {
                for next in chars.by_ref() {
                    if next.is_ascii_alphabetic() {
                        break;
                    }
                }
            } else {
                output.push(ch);
            }
        }
        output
    }

    #[test]
    fn renders_branded_welcome_screen_in_plain_text() {
        let screen = render_welcome("0.1.6", false);

        assert!(!screen.contains('\x1b'));
        assert!(screen.contains("Ro0t_h4ck"));
        assert!(screen.contains("> CLI"));
        assert!(screen.contains(">_"));
        assert!(screen.contains("> Diagnostic & interfaces locales"));
        assert!(screen.contains("> Scan TCP / UDP (loopback)"));
        assert!(screen.contains("> Services, OS & évaluation défensive"));
        assert!(screen.contains("> Historique, rapports & assistant IA"));
        assert!(screen.contains("> Menu interactif (tui)"));
        assert!(screen.contains("> Commandes rapides"));
        assert!(screen.contains("ro0t tui"));
        assert!(screen.contains("ro0t scan --target 127.0.0.1 --yes"));
        assert!(screen.contains("ro0t doctor"));
        assert!(screen.contains("ro0t --help"));
        assert!(screen.contains("Ro0t_h4ck v0.1.6 · sondes actives limitées à localhost"));
    }

    #[test]
    fn colored_welcome_screen_matches_plain_layout() {
        let plain = render_welcome("0.1.6", false);
        let colored = render_welcome("0.1.6", true);

        assert!(colored.contains("\x1b["));
        assert!(colored.contains("\x1b[0m"));
        assert_eq!(strip_ansi(&colored), plain);
    }

    #[test]
    fn welcome_icon_columns_stay_aligned() {
        let screen = render_welcome("0.1.6", false);
        let body = screen.strip_prefix('\n').unwrap_or(&screen);
        let lines: Vec<&str> = body.lines().collect();

        for icon in WELCOME_ICON {
            assert!(icon.chars().count() < WELCOME_RIGHT_COLUMN, "icon: {icon}");
        }
        for index in [0, 2, 3, 5, 6, 7, 8, 9] {
            let line = lines[index];
            assert!(
                line.chars().count() > WELCOME_RIGHT_COLUMN,
                "row {index} is misaligned: {line}"
            );
        }
        assert_eq!(lines[0].chars().nth(WELCOME_RIGHT_COLUMN), Some('>'));
        assert_eq!(lines[2].chars().nth(WELCOME_RIGHT_COLUMN), Some('R'));
        assert!(lines[0].contains("> CLI"));
        assert!(lines[2].contains("Ro0t_h4ck"));
        assert!(lines[5].contains("> Diagnostic & interfaces locales"));
    }
}
