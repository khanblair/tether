// The docs pages: every docs/*.md file, with a list of pages beside the text.

import { readdirSync, readFileSync } from "node:fs";
import { resolve } from "node:path";
import type { Page } from "../layout.ts";
import { site } from "../config.ts";
import { fixLinks, render } from "../markdown.ts";

export type Doc = { name: string; title: string; md: string };

export function loadDocs(docsDir: string): Doc[] {
  return readdirSync(docsDir)
    .filter((f) => f.endsWith(".md"))
    .sort()
    .map((file) => {
      const md = readFileSync(resolve(docsDir, file), "utf8");
      const title = md.match(/^# (.+)$/m)?.[1] ?? file;
      return { name: file.replace(/\.md$/, ""), title, md };
    });
}

export function docPage(doc: Doc, docs: Doc[]): Page {
  const links = docs
    .map((d) => {
      const label = d.name === "README" ? "Index" : d.name;
      const here = d.name === doc.name ? ' aria-current="page"' : "";
      return `<li><a href="${d.name}.html"${here}>${label}</a></li>`;
    })
    .join("");
  const body = `
<div class="wrap docs">
  <aside class="sidebar" aria-label="Docs"><p class="sidebar-title">Docs</p><ul>${links}</ul></aside>
  <article class="prose">${fixLinks(render(doc.md), true)}
    <p class="note docs-foot"><a href="${site.repo}/blob/main/docs/${doc.name}.md">Edit this page on GitHub</a></p>
  </article>
</div>`;
  return {
    path: `docs/${doc.name}.html`,
    title: `${doc.title} | Tether docs`,
    description: `${doc.title}, from the Tether docs.`,
    current: "docs/README.html",
    body,
  };
}
