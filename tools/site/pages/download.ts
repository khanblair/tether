// The download page. The facts come from docs/store/facts.md (F2, F10, F11, N11) and docs/development.md.

import type { Page } from "../layout.ts";
import { site } from "../config.ts";

export function download(): Page {
  const body = `
<div class="wrap">
  <header class="page-head">
    <h1>Download Tether</h1>
    <p class="lede">Tether is in development. The Android app is published on GitHub Releases.</p>
  </header>
  <div class="page-body stack">
    <div class="panels">
      <section class="panel">
        <span class="chip">Available now</span>
        <h2>GitHub Releases</h2>
        <p>The full build, with every feature including Linux mode. It installs next to a Play build if you ever have both.</p>
        <ul>
          <li>Android 10 (API 29) or newer.</li>
          <li>arm64 phones and x86_64 emulators.</li>
        </ul>
        <div class="actions"><a class="btn primary" href="${site.releases}">Open GitHub Releases</a></div>
        <p class="note">Most phones need <code>tether-full-&lt;version&gt;.apk</code>. The universal file, <code>tether-full-universal-&lt;version&gt;.apk</code>, also runs on x86_64.</p>
      </section>
      <section class="panel">
        <span class="chip quiet">Not live yet</span>
        <h2>Google Play</h2>
        <p>A Play build is being prepared. It leaves out Linux mode and the in-app APK updater. The listing is not published yet.</p>
      </section>
    </div>

    <section>
      <h2>Install it</h2>
      <ol>
        <li>Open the release page on your phone and download the APK.</li>
        <li>Open the file. Android asks you to allow installs from your browser or file manager. Allow it for this install.</li>
        <li>Open Tether, add an API key from your model provider, then create or clone a project.</li>
      </ol>
    </section>

    <section>
      <h2>Before you start</h2>
      <p class="callout"><strong>You need an API key.</strong> Tether works with Anthropic, OpenAI, Google Gemini, DeepSeek, and OpenRouter. Your provider bills you for usage. A GitHub account is needed only for GitHub features.</p>
    </section>

    <section>
      <h2>Updates</h2>
      <p>The full build checks GitHub for a newer release about once every 12 hours, and when you open About. The check sends no personal data. The <a href="../privacy/">privacy policy</a> lists every request the app makes.</p>
    </section>
  </div>
</div>`;
  return {
    path: "download/index.html",
    title: "Download Tether for Android",
    description: "Download the Tether Android app from GitHub Releases. Android 10 or newer.",
    body,
  };
}
