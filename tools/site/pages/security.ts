// The security page. Each statement matches a row in docs/store/facts.md or docs/architecture.md.

import type { Page } from "../layout.ts";
import { site } from "../config.ts";

export function security(): Page {
  const body = `
<div class="wrap">
  <header class="page-head">
    <h1>How Tether stays safe</h1>
    <p class="lede">Tether runs an agent that can edit files and run commands. These are the limits it works inside.</p>
  </header>
  <div class="page-body stack">
    <section>
      <h2>You approve before things happen</h2>
      <p>Each tool that changes files, runs code, or reaches the network shows its exact target before it acts: the path, the command, or the address. Permission modes decide what asks first. Plan mode lets the agent read and plan without changing anything.</p>
    </section>
    <section>
      <h2>The agent stays inside the project</h2>
      <p>File tools can reach only the project's workspace folder. A path guard resolves every path and refuses <code>..</code> escapes and symlinks that point outside. A command that needs the network asks once, always for the project, or is denied.</p>
    </section>
    <section>
      <h2>Commands run in a sandbox</h2>
      <p>Commands start in a WebAssembly sandbox inside the app. Linux mode and GitHub Actions are used only when the sandbox cannot do the job.</p>
    </section>
    <section>
      <h2>Outside text is treated as data</h2>
      <p>Text from web pages, MCP servers, and connectors is marked as untrusted before the model reads it. That reduces prompt injection but cannot remove it, so keep approvals on in projects you do not trust.</p>
    </section>
    <section>
      <h2>Keys and secrets</h2>
      <ul>
        <li>API keys and your GitHub token are encrypted with a key in the Android Keystore. They are never written in plain text.</li>
        <li>A saved key shows only after a biometric check, and the screen is marked secure while it shows.</li>
        <li>Saved keys and the GitHub token are removed from log lines before they are written.</li>
        <li>An optional app lock asks for a biometric check when you open Tether.</li>
      </ul>
    </section>
    <section>
      <h2>Network</h2>
      <p>Every outbound address uses HTTPS. The app refuses cleartext traffic, except for the preview server on the phone itself.</p>
    </section>
    <section>
      <h2>Your data on the device</h2>
      <ul>
        <li>Android cloud backup and device-to-device transfer are off for Tether.</li>
        <li>An in-app backup is optional. With a passphrase it is encrypted with Argon2id and ChaCha20-Poly1305.</li>
        <li>A setting hides Tether in screenshots and recent apps. It is off by default.</li>
        <li>Delete all app data removes projects, chats, memory, skills, settings, and saved keys.</li>
      </ul>
    </section>
    <section>
      <h2>Report a problem</h2>
      <p>If you find a security issue, <a href="${site.issues}">open an issue on GitHub</a>. Describe the effect and leave out secrets and exploit details. Ask for a private channel if the details are sensitive. The code review notes are in the <a href="../docs/security-review.html">security review</a>.</p>
    </section>
  </div>
</div>`;
  return {
    path: "security/index.html",
    title: "Security | Tether",
    description: "How Tether keeps an agent on your phone in check: approvals, a path guard, a sandbox, and encrypted keys.",
    current: "security/",
    body,
  };
}
