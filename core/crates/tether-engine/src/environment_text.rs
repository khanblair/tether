use tether_types::PermissionMode;

pub(crate) const ARTIFACT_INSTRUCTION: &str = "You can make documents, slide decks, web pages, images, code files, and tables that the person opens in the app with artifact_create, only when the person asks for such a standalone item. A deck is a slides artifact. The person exports a document as Markdown, Word, or PDF, a deck as Markdown, PowerPoint, or PDF, a table as CSV or Excel, a web page as HTML, an image as SVG, and a code file as text, with Export in the viewer. When asked for a Word, PowerPoint, Excel, or PDF file, make the matching artifact and tell the person to use Export to get that file type. You cannot attach or send files. Never say you cannot make one. To convert an artifact, read it with artifact_read and create a new artifact. You cannot read uploaded .docx, .pdf, or .xlsx files yet, so say so. Files you write in the working folder stay there: never copy them into an artifact, and never use an artifact as a stand-in for a preview of an app or site. If something cannot run, say what is missing.";

pub(super) fn moved_chat_line(folder: Option<&str>) -> Option<String> {
    folder.map(|folder| {
        format!(
            "This session started as a chat. Files made before the move are in the project folder {}, so read older paths in the conversation with that prefix.",
            display_value(folder, 80)
        )
    })
}

/// Cleans project names, pack names, branches, remotes, GitHub names, stack names, and commands
/// before they enter the environment block.
pub(super) fn display_value(value: &str, limit: usize) -> String {
    let mut cleaned = String::new();
    let mut pending_space = false;
    for character in value.chars() {
        if character.is_whitespace() || character.is_control() || is_format(character) {
            // A leading run of separators is dropped, so only a later character can set the space.
            pending_space |= !cleaned.is_empty();
            continue;
        }
        if pending_space {
            cleaned.push(' ');
            pending_space = false;
        }
        cleaned.push(character);
    }

    if cleaned.chars().count() > limit {
        let prefix: String = cleaned.chars().take(limit.saturating_sub(3)).collect();
        cleaned = format!("{prefix}...");
    }
    format!("\"{}\"", cleaned.replace('"', "'"))
}

fn is_format(character: char) -> bool {
    matches!(
        character,
        '\u{00AD}'
            | '\u{0600}'..='\u{0605}'
            | '\u{061C}'
            | '\u{06DD}'
            | '\u{070F}'
            | '\u{0890}'..='\u{0891}'
            | '\u{08E2}'
            | '\u{180E}'
            | '\u{200B}'..='\u{200F}'
            | '\u{202A}'..='\u{202E}'
            | '\u{2060}'..='\u{2064}'
            | '\u{2066}'..='\u{206F}'
            | '\u{FEFF}'
            | '\u{FFF9}'..='\u{FFFB}'
            | '\u{110BD}'
            | '\u{110CD}'
            | '\u{13430}'..='\u{1343F}'
            | '\u{1BCA0}'..='\u{1BCA3}'
            | '\u{1D173}'..='\u{1D17A}'
            | '\u{E0001}'
            | '\u{E0020}'..='\u{E007F}'
    )
}

pub(crate) const fn mode_label(mode: PermissionMode) -> &'static str {
    match mode {
        PermissionMode::Plan => "Plan",
        PermissionMode::Ask => "Ask",
        PermissionMode::AcceptEdits => "Accept edits",
        PermissionMode::Auto => "Automatic",
        PermissionMode::Bypass => "fully automatic",
    }
}

pub(crate) const fn mode_allowance(mode: PermissionMode) -> &'static str {
    match mode {
        PermissionMode::Plan => "read-only investigation; do not edit files or run commands",
        PermissionMode::Ask => "auto-allows reads; other actions ask the user",
        PermissionMode::AcceptEdits => "auto-allows file edits; other actions ask the user",
        PermissionMode::Auto => {
            "auto-allows sandbox runs and file edits; other actions ask the user"
        }
        PermissionMode::Bypass => {
            "auto-allows actions except force pushes; other exceptions ask the user"
        }
    }
}
