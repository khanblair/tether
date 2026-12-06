// The landing page. Claims here come from docs/project-overview.md and docs/store/facts.md.

import type { Page } from "../layout.ts";
import { site } from "../config.ts";

const HOME_ALT =
  "The Tether home screen: a task box that says Fix the failing login test, a project picker, and the Sandbox executor chip.";
const SESSIONS_ALT =
  "The Tether Sessions screen. Sessions that need you are listed first, then earlier sessions with their project and age.";

function hero(): string {
  return `
<section class="band first hero">
  <div class="wrap hero-grid">
    <div class="hero-copy">
      <h1>A coding agent that lives <span class="mark">on your phone</span></h1>
      <p class="lede">Describe a task. Tether reads your project, edits files, and runs commands on the phone. You approve each change.</p>
      <div class="actions">
        <a class="btn primary" href="download/">Download for Android</a>
        <a class="btn" href="docs/README.html">Read the docs</a>
      </div>
      <p class="note">No account. No Tether server. Your own model keys.</p>
    </div>
    <div class="stage">
      <figure class="phone"><img src="assets/app-home.jpg" width="720" height="1616" alt="${HOME_ALT}" fetchpriority="high"></figure>
    </div>
  </div>
</section>`;
}

function proof(): string {
  return `
<section class="proof" aria-label="Tether in numbers">
  <div class="wrap">
    <ul class="stats">
      <li><strong>5</strong><span>model providers, each with your own key</span></li>
      <li><strong>5</strong><span>permission modes, from Plan to Bypass</span></li>
      <li><strong>0</strong><span>servers run by Tether</span></li>
      <li><strong>10+</strong><span>Android version (API 29 and newer)</span></li>
    </ul>
    <p class="providers">Works with Anthropic, OpenAI, Google Gemini, DeepSeek, and OpenRouter.</p>
  </div>
</section>`;
}

function control(): string {
  return `
<section class="band" id="features">
  <div class="wrap split">
    <div class="split-copy">
      <h2>Stay in charge, from anywhere</h2>
      <p>Sessions that need you sit at the top of the list. Approve or stop a run from the app or from a notification.</p>
      <ul class="ticks">
        <li>Five permission modes: Plan, Ask, Accept edits, Auto, and Bypass.</li>
        <li>Each change shows as a diff, per file or per hunk.</li>
        <li>Rewind to a checkpoint if you change your mind.</li>
      </ul>
      <a class="more" href="docs/project-overview.html#core-concepts">How sessions and permission modes work</a>
    </div>
    <div class="split-media">
      <figure class="phone"><img src="assets/app-sessions.jpg" width="720" height="1616" alt="${SESSIONS_ALT}" loading="lazy"></figure>
    </div>
  </div>
</section>`;
}

function executors(): string {
  return `
<section class="band tint">
  <div class="wrap">
    <div class="section-head">
      <h2>Commands run where they run best</h2>
      <p class="lede">Tether tries the fastest place that can do the job, and falls back only when it must.</p>
    </div>
    <ul class="rows">
      <li><h3>Sandbox</h3><p>A WebAssembly sandbox built into the app. It is the first stop for commands.</p><span class="chip quiet">Both builds</span></li>
      <li><h3>Linux mode</h3><p>A Linux environment on the phone, for tools the sandbox cannot run.</p><span class="chip quiet">Full build</span></li>
      <li><h3>GitHub Actions</h3><p>When the phone cannot do the job, the build runs in CI from your own GitHub account.</p><span class="chip quiet">Needs GitHub</span></li>
    </ul>
  </div>
</section>`;
}

function privacy(): string {
  return `
<section class="band" id="privacy">
  <div class="wrap">
    <div class="section-head">
      <h2>Your keys. Your data.</h2>
      <p class="lede">Tether has no account and no server. Everything stays on your phone unless you send it somewhere.</p>
    </div>
    <div class="bento">
      <div class="cell lead"><h3>No Tether server</h3><p>The app talks straight to the model provider you pick, to GitHub, and to any connector, web page, or MCP server you turn on. Tether has no server to send your prompts, code, or keys to.</p></div>
      <div class="cell"><h3>Keys in the Keystore</h3><p>API keys and your GitHub token are encrypted with a key in the Android Keystore. A saved key shows only after a biometric check.</p></div>
      <div class="cell"><h3>HTTPS only</h3><p>The app refuses cleartext traffic. The preview server on the phone is the one exception.</p></div>
      <div class="cell"><h3>Redacted logs</h3><p>Saved keys and your GitHub token are removed from log lines before they are written.</p></div>
      <div class="cell"><h3>Delete it all</h3><p>Delete all app data removes projects, chats, memory, skills, settings, and saved keys.</p></div>
    </div>
    <div class="actions spaced">
      <a class="btn" href="privacy/">Read the privacy policy</a>
      <a class="btn" href="security/">How Tether stays safe</a>
    </div>
  </div>
</section>`;
}

function connectors(): string {
  return `
<section class="band tint">
  <div class="wrap">
    <div class="section-head">
      <h2>Reach your agent from the apps you already use</h2>
      <p class="lede">Connectors are optional and stay off until you set one up.</p>
    </div>
    <ul class="rows">
      <li><h3>Telegram</h3><p>Start a task and answer approval prompts from a private chat with your own bot.</p><span class="chip quiet">Your bot token</span></li>
      <li><h3>Discord</h3><p>The same, in a direct message with your own Discord bot.</p><span class="chip quiet">Your bot token</span></li>
      <li><h3>Google Workspace</h3><p>Create Docs, Sheets, and text files in Google Drive from a session, and read them back. Tether asks Google for per-file access only, so it reaches only the files it creates.</p><span class="chip quiet">Google sign-in</span></li>
    </ul>
    <div class="actions spaced">
      <a class="btn" href="connectors/">See how connectors work</a>
    </div>
  </div>
</section>`;
}

function steps(): string {
  return `
<section class="band">
  <div class="wrap">
    <div class="section-head"><h2>Start in three steps</h2></div>
    <ol class="steps">
      <li><h3>Add a key</h3><p>Paste an API key from Anthropic, OpenAI, Google Gemini, DeepSeek, or OpenRouter.</p></li>
      <li><h3>Open a project</h3><p>Create one, clone a GitHub repository, or import a zip.</p></li>
      <li><h3>Describe the task</h3><p>Watch the agent work. Approve what it does, and push when you are happy.</p></li>
    </ol>
  </div>
</section>`;
}

const FAQ: [string, string][] = [
  ["Do I need a computer?", "No. The agent and its tools run on the phone. Model calls go to the provider you choose, and GitHub Actions is the one build step that runs in CI. It needs only a GitHub account."],
  ["Does Tether have an account or a server?", 'No. Your keys stay on the phone, and the app talks directly to the services you choose. The <a href="privacy/">privacy policy</a> lists every place data can go.'],
  ["Which phones does it run on?", "Android 10 (API 29) or newer, on arm64 or x86_64."],
  ["Where do I get it?", 'From <a href="download/">GitHub Releases</a> today. A Google Play build is being prepared and is not live yet.'],
  ["What does it cost?", "Tether shows the token use and cost of each turn, session, and project, and you can set a budget that pauses the agent. Your model provider bills you directly."],
  ["Is it open source?", "The source is public on GitHub. No license has been chosen yet, so all rights are reserved."],
];

function faq(): string {
  const items = FAQ.map(([q, a]) => `<details><summary>${q}</summary><p>${a}</p></details>`).join("\n      ");
  return `
<section class="band tint" id="faq">
  <div class="wrap">
    <div class="section-head"><h2>Questions</h2></div>
    <div class="faq">
      ${items}
    </div>
  </div>
</section>`;
}

function closing(): string {
  return `
<section class="band">
  <div class="wrap">
    <div class="cta">
      <div class="cta-copy">
        <h2>Try Tether on your phone</h2>
        <p>Download the app from GitHub Releases and add your first key.</p>
      </div>
      <div class="actions"><a class="btn primary" href="download/">Download for Android</a></div>
    </div>
  </div>
</section>`;
}

export function landing(): Page {
  return {
    path: "index.html",
    title: "Tether, a coding agent for your Android phone",
    description: site.description,
    body: [hero(), proof(), control(), executors(), privacy(), connectors(), steps(), faq(), closing()].join("\n"),
  };
}
