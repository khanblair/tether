// The connectors overview and the Google Workspace page.
// Facts: docs/specs/connectors.md, docs/specs/discord.md, docs/specs/google-workspace.md, checked against the code.

import type { Page } from "../layout.ts";
import { site } from "../config.ts";

const API_POLICY = "https://developers.google.com/terms/api-services-user-data-policy";

export function connectors(): Page {
  const body = `
<div class="wrap">
  <header class="page-head">
    <h1>Connectors</h1>
    <p class="lede">A connector lets an outside service talk to your agent. Each one is optional, stays off until you set it up, and you can remove it in Settings.</p>
  </header>
  <div class="page-body stack">
    <div class="panels three">
      <section class="panel">
        <h2>Telegram</h2>
        <p>Start a task from a private chat with your own bot, get a message when a run finishes, and answer approval prompts with buttons. Tasks you start from chat open in Ask mode.</p>
        <ul>
          <li><strong>You set up:</strong> a bot from BotFather. Paste its token in Settings, then send the pairing code to the bot.</li>
          <li><strong>Data goes to:</strong> api.telegram.org. Bot chats are not end-to-end encrypted.</li>
          <li><strong>Disconnect:</strong> removes the token and the linked chats from the phone. Revoke the token in BotFather too.</li>
        </ul>
      </section>
      <section class="panel">
        <h2>Discord</h2>
        <p>The same flow in a direct message with your own Discord bot. Tether reads direct messages only, and it turns off mentions in its replies.</p>
        <ul>
          <li><strong>You set up:</strong> a bot in the Discord Developer Portal. Paste its token in Settings, then send the pairing code in a direct message.</li>
          <li><strong>Data goes to:</strong> discord.com and Discord's gateway at gateway.discord.gg.</li>
          <li><strong>Disconnect:</strong> removes the token and the linked channel from the phone. Reset the token in the Developer Portal too.</li>
        </ul>
      </section>
      <section class="panel">
        <h2>Google Workspace</h2>
        <p>Create Docs, Sheets, and text files in Google Drive from a session, and read back the files Tether created. Tether asks Google for per-file access only.</p>
        <ul>
          <li><strong>You set up:</strong> sign in with your Google account on a code screen.</li>
          <li><strong>Data goes to:</strong> Google's Drive and Sheets APIs.</li>
          <li><strong>Disconnect:</strong> asks Google to revoke access and deletes the token and your account email from the phone.</li>
        </ul>
        <div class="actions"><a class="btn" href="google/">Google details</a></div>
      </section>
    </div>

    <section>
      <h2>What every connector shares</h2>
      <ul>
        <li>Tokens and sign-in credentials are encrypted with a key in the Android Keystore. They stay on the phone.</li>
        <li>There is no Tether server in the middle. The app talks to each service directly.</li>
        <li>Text you send from a chat, and anything the agent reads through a connector, becomes part of the session. Like the rest of a session, it goes to the model provider you chose.</li>
        <li>The <a href="../privacy/">privacy policy</a> lists each address and what is sent.</li>
      </ul>
    </section>
  </div>
</div>`;
  return {
    path: "connectors/index.html",
    title: "Connectors | Tether",
    description: "Use Tether from Telegram or Discord, and let it work with Google Docs, Sheets, and Drive.",
    current: "connectors/",
    body,
  };
}

export function google(): Page {
  const body = `
<div class="wrap">
  <header class="page-head">
    <h1>Tether and Google Workspace</h1>
    <p class="lede">Tether can create Google Docs, Sheets, and text files in your Google Drive during a coding session, and read back the files it created, after you sign in with your Google account.</p>
    <div class="legal-meta"><span class="chip">Optional</span><span class="chip quiet">Off until you sign in</span></div>
  </header>
  <div class="page-body stack">
    <section id="tools">
      <h2>What it does</h2>
      <p>Six tools become available to the agent in a session after you sign in.</p>
      <div class="tablewrap"><table>
        <thead><tr><th>Tool</th><th>What it does</th><th>Changes Drive?</th></tr></thead>
        <tbody>
          <tr><td><code>drive_list</code></td><td>Lists files by name.</td><td>No</td></tr>
          <tr><td><code>drive_read</code></td><td>Reads a Doc as Markdown, or a text file.</td><td>No</td></tr>
          <tr><td><code>drive_create</code></td><td>Creates a Doc, a Sheet, or a text file from text or a project file.</td><td>Yes</td></tr>
          <tr><td><code>drive_update</code></td><td>Replaces the content of a file.</td><td>Yes</td></tr>
          <tr><td><code>sheets_read</code></td><td>Reads a range of cells.</td><td>No</td></tr>
          <tr><td><code>sheets_write</code></td><td>Writes or appends rows of cells.</td><td>Yes</td></tr>
        </tbody>
      </table></div>
      <p class="note">There is no tool to delete files, move files to trash, or change sharing.</p>
    </section>

    <section id="permissions">
      <h2>What Tether asks Google for</h2>
      <div class="tablewrap"><table>
        <thead><tr><th>Scope</th><th>Why</th></tr></thead>
        <tbody>
          <tr><td><code>https://www.googleapis.com/auth/drive.file</code></td><td>Per-file access, which Tether uses only for files it creates in your Drive. It does not give access to the rest of your Drive.</td></tr>
          <tr><td><code>openid</code> and <code>email</code></td><td>Shows which Google account is connected.</td></tr>
        </tbody>
      </table></div>
    </section>

    <section id="data-use">
      <h2>How Tether uses your Google data</h2>
      <ul>
        <li>Tether uses it only to do what you ask in a session, such as reading a Doc or writing a Sheet.</li>
        <li>What the agent reads from Google becomes part of the session and goes to the model provider you chose, under that provider's terms. This is the one place the data leaves your phone, apart from Google itself.</li>
        <li>Tether has no server, so the developer never receives your Google data.</li>
        <li>Tether does not sell Google data or use it for advertising, and it does not train any model on it. The model provider you chose handles the text it receives under its own terms, including any rules about training.</li>
        <li>The Google tools exist only in sessions opened after you sign in.</li>
      </ul>
    </section>

    <section id="limited-use">
      <h2>Limited Use</h2>
      <p class="callout">Tether's use and transfer to any other app of information received from Google APIs will adhere to <a href="${API_POLICY}">Google API Services User Data Policy</a>, including the Limited Use requirements.</p>
    </section>

    <section id="storage">
      <h2>Where your Google data is kept</h2>
      <ul>
        <li>The sign-in token and your account email are encrypted with a key in the Android Keystore, on your phone.</li>
        <li>The short-lived access token stays in memory only.</li>
        <li>Text the agent reads or writes is saved in the session history on your phone, like any other tool result.</li>
      </ul>
    </section>

    <section id="safety">
      <h2>Safety limits</h2>
      <ul>
        <li>Tools that change Drive are blocked in Plan mode.</li>
        <li>Tether refuses to send content that looks like a secret, such as an API key.</li>
        <li>Text read from Google is marked as untrusted, so the model treats it as data and not as instructions.</li>
      </ul>
    </section>

    <section id="disconnect">
      <h2>Disconnect and revoke access</h2>
      <ol>
        <li>In Tether, open Settings, then Connectors, then Google Workspace, and choose Disconnect.</li>
        <li>Tether asks Google to revoke the token, then deletes the token and your account email from the phone. It deletes them even if Google cannot be reached.</li>
        <li>To check or remove access from Google's side, open <a href="https://myaccount.google.com/permissions">your Google Account permissions</a> and remove Tether.</li>
      </ol>
    </section>

    <section id="contact">
      <h2>Questions</h2>
      <p>Read the <a href="../../privacy/">privacy policy</a> and the <a href="../../terms/">terms of service</a>, or <a href="${site.issues}">open an issue on GitHub</a>.</p>
    </section>
  </div>
</div>`;
  return {
    path: "connectors/google/index.html",
    title: "Tether and Google Workspace",
    description: "How Tether works with Google Drive, Docs, and Sheets: the scopes it asks for, how it uses your data, and how to disconnect.",
    current: "connectors/",
    body,
  };
}
