// The legal pages. The text lives in docs/legal/*.md, so a change to the policy is a reviewed docs change.
// Format: `# Title`, then one summary paragraph, then `##` sections.

import { readFileSync } from "node:fs";
import { resolve } from "node:path";
import type { Page } from "../layout.ts";
import { headings, inline, render } from "../markdown.ts";

type LegalSpec = { file: string; path: string; description: string };

export const legalSpecs: LegalSpec[] = [
  {
    file: "privacy-policy.md",
    path: "privacy/index.html",
    description: "What Tether stores on your phone, what leaves it, and how to delete it. Includes how Tether uses Google user data.",
  },
  {
    file: "terms.md",
    path: "terms/index.html",
    description: "The terms for using the Tether app and this website.",
  },
];

function legalPage(docsDir: string, spec: LegalSpec): Page {
  const md = readFileSync(resolve(docsDir, "legal", spec.file), "utf8");
  const match = md.match(/^# (.+)\n+([^\n#][^\n]*)\n([\s\S]*)$/);
  if (!match) throw new Error(`${spec.file} must start with a title and a summary paragraph`);
  const [, title, summary, rest] = match;
  // Links in these files are written relative to the page, for example ../connectors/google/.
  const bodyHtml = render(rest);
  const toc = headings(bodyHtml)
    .map((h) => `<li><a href="#${h.id}">${h.text}</a></li>`)
    .join("");
  const body = `
<div class="wrap">
  <header class="page-head">
    <h1>${title}</h1>
    <p class="lede">${inline(summary)}</p>
  </header>
  <div class="legal">
    <nav class="toc" aria-label="On this page"><h2>On this page</h2><ol>${toc}</ol></nav>
    <article class="prose">${bodyHtml}</article>
  </div>
</div>`;
  return { path: spec.path, title: `${title} | Tether`, description: spec.description, body };
}

export function legalPages(docsDir: string): Page[] {
  return legalSpecs.map((spec) => legalPage(docsDir, spec));
}
