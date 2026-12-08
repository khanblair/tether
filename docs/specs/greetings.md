# Greetings on empty start screens

Status: built for P13-33 on `feat/p13-empty-chat`. The words are in `android/app/src/main/res/values/strings_greetings.xml`.

## 1. Why

A new chat or session used to open with dashboard blocks: a Continue row and a card of what the session loads. Blair wants a clean empty screen, like Claude or Codex: one calm line and a few ideas to tap. The Continue row is not needed, because the drawer lists recent sessions. What a session loads moved to the session menu (**What is loaded**, which opens the Context screen).

## 2. Decisions (Blair, 7 Dec 2026)

| Question | Answer |
|---|---|
| What does an empty screen show? | A greeting, and 3 or 4 suggestion chips under it. A tap on a chip puts its text in the composer. |
| What happens to Continue and the loaded context? | Continue is dropped from Home. The loaded context is a row in the session menu. |
| How is the line chosen? | One shared component. Each kind of screen has its own set. The line is picked when the app opens, and it must change from day to day. |
| What is the line about? | Mood or feeling. Never the time of day. |
| Tone | Calm and plain. The profile name appears in about half of the lines, and is left out when it is not set. At least 80 lines in all. No emoji, no em-dashes. |

## 3. How it works

- `GreetingBlock` (design system) draws the greeting and the chips. It holds no state.
- `StartGreeting` (app, `app/tether/greeting/`) picks the words for a `GreetingKind` and calls `GreetingBlock`.
- `GreetingSource` holds the profile name and a seed. The seed is drawn on the first read after the app starts, and again when the local date changes. A greeting therefore holds still on a screen while the app is open, and differs from one day, or one launch, to the next. The seed is never read from the clock, so the line does not follow the time of day.
- `pickGreeting` is pure. With no name it chooses from the plain lines. With a name, half of the picks use a named line, where `%1$s` stands for the name. The same seed always gives the same line.
- `MainActivity` provides the source through `LocalGreetingSource`, so a screen only names its kind.

## 4. Where it shows

| Kind | Screen | Lines |
|---|---|---|
| Chat | Home with no project chosen, and the empty screen of a new chat | 14 plain, 14 named, 4 suggestions |
| Project | Home with a project chosen, and the empty screen of a new project session | 14 plain, 14 named, 4 suggestions |
| Artifacts | The Artifacts screen when the library has no artifact (a search with no match keeps its own line) | 14 plain, 14 named, 4 suggestions |

On Home the greeting sits in the middle of the body. When a restore banner, a missing key notice, or the Needs you card is showing, they stay at the top and the greeting follows them.

A tap on a chip uses the screen's own composer, so nothing is sent until the person presses Send:
- Home hands the text to the composer the same way it hands back a message that did not start.
- A session screen passes the text as the composer's starting draft and starts the composer again (`composerKey`).
- The Artifacts prompt box does the same as Home.

The greeting shows in an empty session only after the transcript has loaded, so an older session does not flash it.

## 5. Not built

- Other empty starts, such as an empty Scheduled tasks list, keep their own empty text. A new `GreetingKind` adds one: three lists in `strings_greetings.xml`, and one enum entry.
- The chips are the same four every time. Rotating them is a later choice.

## 6. Checks

`GreetingStringsTest` reads the strings file: at least 80 greeting lines, no repeats, one placeholder in each named line and none in the plain ones, 3 or 4 suggestions per kind, and no em-dash, emoji, or time-of-day word. `GreetingSourceTest` covers the seed, the name, and the picker.
