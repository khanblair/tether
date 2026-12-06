// Markdown rendering shared by the docs pages and the legal pages.

import { Marked } from "marked";
import { site } from "./config.ts";

export function slug(text: string): string {
  return text
    .toLowerCase()
    .replace(/<[^>]+>/g, "")
    .replace(/[`*_]/g, "")
    .replace(/[^\p{L}\p{N}\s-]/gu, "")
    .trim()
    .replace(/\s/g, "-");
}

const marked = new Marked({
  gfm: true,
  renderer: {
    heading({ tokens, depth }) {
      const html = this.parser.parseInline(tokens);
      return `<h${depth} id="${slug(html)}">${html}</h${depth}>\n`;
    },
  },
});

export function render(md: string): string {
  return marked
    .parse(md, { async: false })
    .replace(/<table>/g, '<div class="tablewrap"><table>')
    .replace(/<\/table>/g, "</table></div>");
}

export function inline(md: string): string {
  return marked.parseInline(md, { async: false });
}

/** Rewrites links to other docs (`x.md`) and to repo files (`../x`) so they work on the site. */
export function fixLinks(html: string, fromDocs: boolean): string {
  return html
    .replace(/href="([^":#]+)\.md(#[^"]*)?"/g, (_m, p: string, hash = "") => {
      return `href="${fromDocs ? "" : "docs/"}${p.replace(/^\.\//, "")}.html${hash}"`;
    })
    .replace(/href="\.\.\/([^"]+)"/g, (_m, p: string) => `href="${site.repo}/blob/main/${p}"`);
}

export type Heading = { id: string; text: string };

/** The `##` headings of a rendered page, for a table of contents. */
export function headings(html: string): Heading[] {
  return [...html.matchAll(/<h2 id="([^"]+)">(.*?)<\/h2>/g)].map((m) => ({
    id: m[1],
    text: m[2].replace(/<[^>]+>/g, ""),
  }));
}

/** Escapes text for use inside an HTML attribute or element. */
export function esc(text: string): string {
  return text.replace(/&/g, "&amp;").replace(/</g, "&lt;").replace(/>/g, "&gt;").replace(/"/g, "&quot;");
}
