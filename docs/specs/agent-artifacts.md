# Agent-made artifacts

Status: scoped on 7 Dec 2026 from Blair's answers. Not built. Nothing is committed and no GitHub issue exists until Blair says so.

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

Out of scope: React, Mermaid, slides, spreadsheets with formulas, and any binary file. A body is at most 512 KiB; a larger body is refused with a message the agent can read (a proposal; Blair may change it).

## 4. Data

Reuse the library in `tether-artifacts` (ids, metadata with the source project and session, revision history, and the revision conflict check). Add one payload family for the formats above: `format`, an optional `language`, and `text`. Old artifacts keep their `ArtifactKind` payloads. The format is checked on every save: SVG and HTML are stored as text and are never run outside the sandbox. A Text artifact keeps up to 50 versions, and the stored history is also capped at 2 MiB of version text: the oldest versions are dropped first, and the newest two always stay. The library file is written compactly. Renaming a Text artifact changes only its title: the version number and the history do not change. A refused body comes back with a short reason, which the viewer and the agent both show. Backup and restore include the artifacts folder (`artifacts/artifacts.json`), the same as memory and skills.

## 5. Agent tools

In chats and in project sessions, three tools in the engine tool list:

- `artifact_create(title, format, language?, content)` returns the id and version 1.
- `artifact_update(id, content, expected_version, note?)` saves the next version. It fails with a conflict if the person saved a version since `expected_version`, so the agent never overwrites a hand edit.
- `artifact_read(id)` returns the current body and version. The agent reads before it updates a long body.

The tool result names the artifact, so the transcript card (section 6) is the exact target the person sees. Each call is saved to the session as a normal tool call. In Ask mode these tools need no approval, because they change only the app's own library and never a workspace file (open question 1). The chat tool list test and the project tool list test both change.

## 6. Android

- **Card in the transcript.** A tool call to `artifact_create` or `artifact_update` shows an artifact card: format icon, title, "Version 3". Tapping it opens the viewer. Reuse the tool card layout from `session/cards`.
- **Viewer** (a screen, not a sheet): top bar with the title and a 3-dots menu. Two tabs, Preview and Source. Actions: Copy, Export through the system picker, Versions, Edit, and Open session. Versions is a sheet listing each version with its author (agent, you, or restore) and time; Restore adds a new version. Edit opens the source in a plain text field (`TetherTextField`, monospace); Save adds a version, and a conflict banner appears if the agent saved meanwhile. An agent update while the viewer is open shows a "New version" banner that reloads it.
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

## 9. Open

1. Should `artifact_create` and `artifact_update` need approval in Ask mode? Proposed: no.
2. The 512 KiB body cap.
3. Should the agent see the person's hand edits some other way than `artifact_read`? Proposed: no, only through `artifact_read`. A system note cannot carry it, because providers drop system notes.
