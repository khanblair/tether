# Agent-made artifacts

Status: the Text kind, tools, and viewer shipped in P13-31. The section 9 decisions (5 MiB body limit, one folder per artifact, paged `artifact_read`) are built in P13-32. P13-36 added the Slides format (section 10) and P13-37 added the Word, PowerPoint, Excel, and PDF export of section 10.4 to 10.5.

## 1. Why

Artifacts today (issue #229, decision D53, shipped in #266) are a library of work that a person writes by hand: five block editors (Docs, Slides, Sheets, Design, Data), ten templates, and a Create button. The agent has no tool to make one. The only way in from a session is that the person picks a message and saves it.

Blair wants Artifacts to work like Claude and Codex: the agent creates the artifact, the person reads it and asks for changes.

Blair's decisions, 7 Dec 2026:

| Question | Answer |
|---|---|
| How do artifacts work? | The agent creates them. The person opens one and asks the agent for changes, and can also edit the source by hand. |
| What happens to the five editors, the templates, and Create? | Hide the old Create button and the Templates view. Artifacts already saved still open in their old editor. Delete the old code in a later cleanup. |
| How does a person start one? | A prompt box at the bottom of the Artifacts screen, with a dropdown that holds the selected format. The format can change until a message is sent. |

## 2. Words

- **Artifact**: a titled item with a format, a text body, and a version list. It is made by the agent or saved from a message.
- **Version**: one saved body. Every create, agent update, hand edit, and restore adds a version. Versions are never rewritten.
- **Old artifact**: an artifact saved before this change, with one of the five editor kinds. It keeps its editor.

## 3. Formats

One text body per version, one format per artifact. The format never changes after create.

| Format | Body | Shown as |
|---|---|---|
| Document | Markdown | Rendered text |
| Web page | One HTML file | Sandboxed preview, network off (the inline preview of `docs/specs/preview.md`) |
| Image | One SVG | Rendered image |
| Code | One file, with a language label | Monospace text |
| Table | CSV | A table |
| Slides | Markdown deck (section 10) | One card per slide |

Out of scope: React, Mermaid, spreadsheets with formulas, and any binary body. A document, a deck, and a table export as Word, PowerPoint, and Excel files (section 10), but what is stored is always text. A body is at most 5 MiB (Blair's decision, 7 Dec 2026); a larger body is refused with a message the agent can read. No model can write 5 MiB in one tool call, so the limit mostly matters for a hand edit and for Save as artifact. One tool call carries at most 256 KiB of arguments for every tool (it was 16 KiB until 17 Dec 2026, which made a long page or deck fail with "tool arguments exceed the limit"), so one `artifact_create` or `artifact_update` call writes a body of up to about 256 KiB. `artifact_update` replaces the whole body, so it cannot build a longer body in steps; a body over that size can only come from a hand edit or Save as artifact. A tool name that a model sends with a provider prefix, such as `google:artifact_create`, is read as the plain name when the prefix is lowercase letters, digits, or underscores and the rest is a tool the app owns.

## 4. Data

Reuse the library in `tether-artifacts` (ids, metadata with the source project and session, revision history, and the revision conflict check). Add one payload family for the formats above: `format`, an optional `language`, and `text`. Old artifacts keep their `ArtifactKind` payloads. The format is checked on every save: SVG and HTML are stored as text and are never run outside the sandbox. A Text artifact keeps up to 50 versions, and the stored history is also capped at 16 MiB of version text: the oldest versions are dropped first, and the newest two always stay. Each artifact is its own folder under `artifacts/items/<id>/`: a small `meta.json` (title, format, version, and the version index), `payload.json` (the current body), and one `revisions/<n>.json` per kept version. The list reads only the small files and a save writes only that artifact. A save writes the new version file first, then `meta.json` (the commit point), then `payload.json`; if the write of `payload.json` fails, `meta.json` goes back to its old content, and opening the library repairs a `payload.json` that is older than the newest version in `meta.json` from that version file. A library saved in the older single file, `artifacts.json`, moves over once, the first time the app opens it, and nothing is lost. Renaming a Text artifact changes only its title: the version number and the history do not change. A refused body comes back with a short reason, which the viewer and the agent both show. Backup and restore include the artifacts folder, the same as memory and skills, and an older backup that holds `artifacts.json` still restores.

## 5. Agent tools

In chats and in project sessions, three tools in the engine tool list:

- `artifact_create(title, format, language?, content)` returns the id and version 1. A `language` sent with any format other than `code` is ignored, because models often send one with a page, and an error would show a failed step to the person before the retry.
- `artifact_update(id, content, expected_version, note?)` saves the next version. It fails with a conflict if the person saved a version since `expected_version`, so the agent never overwrites a hand edit.
- When to use them: only when the person asks for a standalone document, page, image, code file, or table. The environment line and the `artifact_create` description both say that files written in the working folder stay there, and that an artifact is never a copy of project files or a stand-in preview of an app or site. If an app cannot run, the agent says what is missing. A real session once saved a one-file copy of a Vite app as a web page artifact because the dev server could not run, which is why the wording is explicit.
- `artifact_read(id, offset?, limit?)` returns the current version and one slice of the body: at most 64 KiB per call, with `total_bytes` and `next_offset`. The agent calls it again with `next_offset` until that is null, because the tool loop clips other tool results over 16 KiB and the agent must see the whole body before it updates one. This result is not clipped.

The tool result names the artifact, so the transcript card (section 6) is the exact target the person sees. Each call is saved to the session as a normal tool call. In Ask mode these tools need no approval, because they change only the app's own library and never a workspace file (decision 1). The chat tool list test and the project tool list test both change.

## 6. Android

- **Card in the transcript.** A tool call to `artifact_create` or `artifact_update` shows an artifact card: format icon, title, "Version 3". Tapping it opens the viewer. Reuse the tool card layout from `session/cards`.
- **Viewer** (a screen, not a sheet): top bar with the title, a small line under it (the format, then "v2" when the version is not the first, or "v2 of 5" for an old version), the Preview and Source icons (the chosen one on a neutral pill, hidden while editing), and a 3-dots menu. Actions: Copy, Export through the system picker, Versions, Reload (shows the newest version and draws the preview again), Edit, and Open session. Versions is a sheet listing each version with its author (agent, you, or restore) and time; Restore adds a new version. Edit opens the source in a plain text field (`TetherTextField`, monospace); Save adds a version, and a conflict banner appears if the agent saved meanwhile. An agent update while the viewer is open shows a "New version" banner that reloads it.
- **Library with a prompt box.** The Artifacts screen keeps search and a filter by format (the five formats, plus Old). The Create button and the Templates view are gone. The composer sits at the bottom of the screen, and above it a format dropdown shows the selected format (Document by default). The person can switch the format as long as no message has been sent. Send starts a chat for that artifact, opens the real session screen, and the agent makes the artifact with `artifact_create` in that format. When the first artifact arrives, the viewer opens over the chat once. After Send the format is fixed, because an artifact's format never changes (section 3); the viewer shows it as a label. The person then asks for changes in the same chat. Old artifacts show an "Editor" label and open in their old editor.
- **Artifact intent.** Send starts the chat the way Home does. The first message gets a short line before the text, such as "Make a document: ", so the model knows the format the person picked and the person sees the same words in the transcript. A system note would not do: every provider adapter leaves system notes out of the request. The line is added only when a message is sent, so leaving the screen without sending leaves no session behind.
- **Save as artifact** on a message (`SessionArtifactProposalSheet`) stays and now makes a Document.
- Strings go in `strings.xml`. The accent color means "your move" only, so the card uses neutral tones.

## 7. Order of work

1. Core: the payload family, the three tools, tests, and the tool list tests (Codex, Luna first). Regenerate the bindings.
2. Android gateway and the library changes: hide Create and Templates, the format filter (Haiku writes, Claude wires).
3. Android card and viewer, with Versions and Edit (Haiku writes, Claude wires).
4. Docs: `docs/ui-rules.md`, `docs/ui-registry.md`, `docs/product-scope.md` (v1.2 row), tracker.

## 8. Done when

- In a chat and in a project session, the agent creates a Document, a Web page, an Image, a Code file, and a Table, and each shows a card and opens in the viewer.
- The agent updates an artifact, the version count rises, and Restore brings an old version back as a new one.
- A hand edit and an agent update at the same time never lose either: one gets a conflict message.
- The Artifacts screen has a prompt box with a format dropdown that can change until Send; Send opens a chat that makes the artifact, and the viewer opens on it. The old Create button and Templates are gone, and an artifact saved before this change still opens in its editor.
- `just check` and `just commits` pass.

## 9. Decisions

Resolved with Blair on 7 Dec 2026:

1. `artifact_create` and `artifact_update` need no approval in any mode, Plan included. They change only the app's own versioned library.
2. The body limit is 5 MiB.
3. The agent learns about the person's hand edits only through `artifact_read` (or a refused update). A system note cannot carry it, because providers drop system notes.
4. The library is one folder per artifact (section 4), because a 5 MiB body would make one shared file 10 MiB or more.
5. `artifact_read` pages itself (section 5).

## 10. Slides and Office exports (P13-36 and P13-37)

Blair asked on 17 Dec 2026 why the agent says it cannot make a PowerPoint, Word, or Excel file. The cause is in the design, not only in the wording. An artifact holds one text body in one of five formats, `write_file` writes text only, and a chat has no shell. The agent has no way to put a binary file in the library, and its tool text says only five formats exist. Decision D96 keeps the text body as the source of truth and adds the missing pieces on top of it.

### 10.1 The rule

- The stored body stays text. Versions, agent edits, conflict checks, search, and the 5 MiB limit do not change.
- A new `slides` format holds a deck as Markdown (section 10.2).
- Export turns the text into a real Office file or a PDF at the moment the person asks (section 10.4). The agent never sends or attaches a file. The person exports from the viewer.
- To convert, the agent reads one artifact with `artifact_read` and creates a new artifact in the target format (a document into a deck, a table into a document). Conversion works between artifacts only. Reading an uploaded `.docx`, `.pdf`, or `.xlsx` is not built, and the agent says so when asked.

### 10.2 The slides format

A deck is Markdown with these rules, so the agent, the viewer, and the exporters read it the same way.

- A line that holds only `---` ends a slide. A deck has 1 to 100 slides. A slide with no text is dropped. A deck with no slide left is refused with a message the agent can read.
- The first `#` or `##` line of a slide is its title. Any later heading in the slide is shown as a bold line.
- The body is paragraphs, bullet lists (`-` or `*`, two levels, the second indented by two or more spaces), numbered lists, fenced code, and the inline marks of section 10.3. Tables, images, and HTML are not drawn on a slide and show as plain text.
- A slide that has a title and at most one paragraph and no list is a title slide: the title is centered and the paragraph is the subtitle. Every other slide is a content slide.
- A slide that holds more than fits is not split. PowerPoint is asked to shrink the text, and the agent is told to keep a slide to about six bullets.

### 10.3 The Markdown subset

Document export and slide bodies read the same subset. Blocks: headings 1 to 6, paragraphs, bullet and numbered lists up to three levels, block quotes, fenced code, pipe tables, and a horizontal rule (documents only). Inline: bold, italic, bold and italic, inline code, links, and images (the alt text only, because no binary body is stored). Anything else is kept as plain text. The reader never fails, so every valid text body exports.

### 10.4 Export matrix

The core exports a text body through `export_text_body(title, format, text, target)`, and the app reaches it through the FFI call `export_body`. Both take the text that was on screen, so an older version in the viewer exports as shown and not as the newest version.

| Format | Export choices | Made by |
|---|---|---|
| Document | Markdown (`.md`), Word (`.docx`), PDF (`.pdf`) | `.docx` by the core, PDF by Android |
| Slides | Markdown (`.md`), PowerPoint (`.pptx`), PDF (`.pdf`) | `.pptx` by the core, PDF by Android |
| Table | CSV (`.csv`), Excel (`.xlsx`) | `.xlsx` by the core |
| Web page, Image, Code | One source file, as before | The core |

The core writes `.docx`, `.pptx`, and `.xlsx` with the approved `zip` library (deflate only) and hand-written XML, the way the old workbook export already does. No new library is added (library-docs.md section 1). If a task seems to need one, the work stops and the pull request says why.

### 10.5 File rules

- **Word.** A4, 1 inch margins. Styles for Heading 1 to 6 (a leading `#` line is Heading 1), quote, and code (monospace, shaded), and lists with bullets or numbers in three levels. Each list counts from 1 on its own. Bold, italic, and inline code runs. Links with `http`, `https`, or `mailto` are real hyperlinks; any other scheme (for example `javascript:` or `file:`) is written as plain text. Tables have grid borders and a bold header row. The core properties carry the artifact title.
- **PowerPoint.** 16:9. One master, two layouts (Title, Title and Content), one neutral theme. Text lives in the title and body placeholders, with shrink on overflow. No images, notes, or animation.
- **Excel.** One sheet named from the title (at most 31 characters, with `[ ] : * ? / \` removed; two sheets that would get the same name, ignoring case, get a numbered suffix). The first CSV row is the bold, frozen header. A cell that is a plain decimal number is stored as a number and the rest as text. Column widths follow the longest cell, up to 60 characters. The CSV reader follows RFC 4180 (quotes, commas and newlines inside quotes, CRLF).
- **Formula safety.** A spreadsheet can run a formula that a cell holds, so every CSV and Excel export is checked. In CSV, a text cell that starts with `=`, `+`, `-`, `@`, a tab, or a carriage return gets a leading `'` so Excel and Sheets read it as text; a cell that is a plain number, such as `-5`, is left as it is. In Excel, a table cell that is not a plain number is stored as text, so a CSV cell that starts with `=` never becomes a formula, and a formula in a Sheets artifact is refused (the export fails and names the cell) when it calls `WEBSERVICE`, `HYPERLINK`, `DDE`, `CALL`, `REGISTER`, `REGISTER.ID`, `EXEC`, `RTD`, `FILTERXML`, or `IMPORTDATA`, or when it holds `|` or `[` outside a quoted string, which are the marks of an external reference.
- **PDF.** Android draws it with `PdfDocument`: A4 portrait with wrapping and page breaks for a document, one 16:9 page per slide for a deck. The core's old PDF writer is for old artifacts only: it does not wrap lines and draws every character outside ASCII as `?`, so it is not used for text artifacts.
- **Opens everywhere.** Each file must open in Word, PowerPoint, Excel, Google Docs, Slides, and Sheets, and in LibreOffice. A passing unit test is not proof of that, because a well-formed zip can still be refused. The developer check loads every sample with python-docx, python-pptx, and openpyxl and renders it with LibreOffice (or Quick Look on a Mac); these are tools on the developer's computer, not dependencies. Blair's device check is to export each kind, open it from the share sheet, and open the file in the matching Google app.

### 10.6 What the agent is told

The tool text and the environment line name the exports: a document exports as Markdown, Word, or PDF, a deck as Markdown, PowerPoint, or PDF, and a table as CSV or Excel. They give the slide convention in one short block, tell the agent that when asked for a Word, PowerPoint, Excel, or PDF file it makes the matching artifact and the person gets the file with Export in the viewer, tell it to convert by reading one artifact and creating another, and say plainly that an uploaded `.docx`, `.pdf`, or `.xlsx` cannot be read yet. Engine tests assert these phrases, because a model refuses what its instructions say it cannot do.

### 10.7 Android

- The format dropdown on the Artifacts screen, the format filter, and the card icon gain Slides. The first message gets the line "Make a slide deck: ". An old Slides artifact keeps its editor and its place under Old; the two are different things and must not share a route or a label.
- The viewer Preview for a deck is a pager of slide cards with "2 of 9". The Source tab shows the Markdown.
- A web page runs inside one frame that fills the preview. The preview WebView gives the top page a height of 0 for `vh` units and percent heights (measured over DevTools on the Android 16 emulator: the layout viewport is right, but `100vh`, `100svh`, and `height: 100%` on an absolute box all resolve to 0), so a page that centers itself that way sat at the top edge. A frame has its own viewport, where the same page lays out as in a browser. A picture (SVG) needs no frame.
- Export opens a sheet that lists the choices of section 10.4 for that artifact. Each choice writes through the system file picker, which lists Google Drive when the Drive app is installed, so sending a file to Drive is the picker. The Office files come from the core; PDF is drawn on the phone.
- Strings go in `strings.xml`. The accent color means "your move" only.

### 10.8 Not in this change

Reading uploaded or existing `.docx`, `.pdf`, and `.xlsx` files; importing Office files into the library; slide images, charts, speaker notes, themes, and animation; Excel formulas and several sheets; a button in the viewer that uploads to Drive through the connector; editing in an Office format.

### 10.9 Done when

P13-36:

- The agent makes a deck with `artifact_create` and format `slides` in a chat and in a project session, and the viewer shows it as slide cards. A deck exports as Markdown.
- Asked for a PowerPoint, the agent makes a `slides` artifact and tells the person to use Export to get the file, with no refusal. Asked to turn a document into a deck, it reads the document and makes a deck.
- Old Slides artifacts still open in their editor.
- A web page that centers itself with `100vh` or `height: 100%` shows centered in the viewer.
- `just check` and `just commits` pass.

P13-37:

- Export gives `.docx` for a document, `.pptx` for a deck, `.xlsx` for a table, and a PDF for a document and for a deck, and each opens in the matching Office app and Google app.
- The tool text and the environment line name these exports, and an engine test asserts the phrases.

### 10.10 Order of work

1. P13-36, core contract (Codex, Luna): the `slides` format and its validation, the shared Markdown subset reader, the tool text and environment line with their tests, the FFI surface, and regenerated bindings. A stub writer is not added: each export variant arrives with its real writer in P13-37.
2. P13-36, Android (Haiku writes, Claude wires): the Slides entries, the deck preview, and the viewer header.
3. P13-37, core writers, one task at a time because each adds an `ExportFormat` variant in the same files (Codex, Luna): Word, PowerPoint, Excel from CSV.
4. P13-37, Android: the export sheet with a choice per format, and the PDF drawing.
5. Docs: `docs/ui-rules.md`, `docs/ui-registry.md`, `docs/product-scope.md`, the tracker.
6. Check: the developer check of section 10.5 on real exports, then Blair on the emulator.
