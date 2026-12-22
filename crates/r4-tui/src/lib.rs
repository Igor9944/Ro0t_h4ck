//! Interactive terminal menu UI (zero external dependencies) for Ro0t_CLI.

use std::io::{self, BufRead, Write};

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
}
