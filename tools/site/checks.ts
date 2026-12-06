// Checks on the built site. The build fails when one of them finds a problem, so a broken link,
// a missing page title, or a placeholder in a legal page never reaches GitHub Pages.

import { existsSync, readdirSync, readFileSync, statSync } from "node:fs";
import { posix, relative, resolve } from "node:path";

const VOID = new Set(["area", "base", "br", "col", "embed", "hr", "img", "input", "link", "meta", "source", "track", "wbr"]);

/** Text the Google OAuth review and Play review look for. A page that loses it fails the build. */
const REQUIRED: Record<string, string[]> = {
  "privacy/index.html": ["Google API Services User Data Policy", "Limited Use", "drive.file"],
  "connectors/google/index.html": ["Google API Services User Data Policy", "Limited Use", "drive.file"],
  "index.html": ["privacy/", "terms/"],
};

function walk(dir: string): string[] {
  return readdirSync(dir).flatMap((name) => {
    const full = resolve(dir, name);
    return statSync(full).isDirectory() ? walk(full) : [full];
  });
}

function stripCode(html: string): string {
  return html
    .replace(/<!--[\s\S]*?-->/g, "")
    .replace(/<script[\s\S]*?<\/script>/g, "<script></script>")
    .replace(/<style[\s\S]*?<\/style>/g, "<style></style>");
}

function balanced(html: string): string | null {
  const stack: string[] = [];
  for (const m of stripCode(html).matchAll(/<(\/?)([a-zA-Z][a-zA-Z0-9-]*)\b[^>]*?(\/?)>/g)) {
    const [, closing, name, selfClosing] = m;
    const tag = name.toLowerCase();
    if (VOID.has(tag) || selfClosing) continue;
    if (!closing) {
      stack.push(tag);
      continue;
    }
    const open = stack.pop();
    if (open !== tag) return `</${tag}> closes <${open ?? "nothing"}>`;
  }
  return stack.length ? `<${stack[stack.length - 1]}> is never closed` : null;
}

function resolveTarget(from: string, href: string, hasBase: boolean): { file: string; hash: string } | null {
  if (/^([a-z][a-z0-9+.-]*:|\/\/)/i.test(href)) return null;
  const [pathPart, hash = ""] = href.split("#");
  const query = pathPart.split("?")[0];
  let target = query === "" ? (hasBase ? "index.html" : from) : posix.normalize(posix.join(hasBase ? "" : posix.dirname(from), query));
  if (target === "./" || target === ".") target = "";
  if (target.startsWith("../")) return { file: target, hash };
  if (target === "" || target.endsWith("/")) target += "index.html";
  return { file: target, hash };
}

export function checkSite(out: string, expectedPages: string[]): string[] {
  const problems: string[] = [];
  const files = new Set(walk(out).map((f) => relative(out, f).split("\\").join("/")));
  const pages = [...files].filter((f) => f.endsWith(".html"));
  const ids = new Map<string, Set<string>>();

  for (const expected of expectedPages) {
    if (!files.has(expected)) problems.push(`missing page ${expected}`);
  }

  for (const page of pages) {
    const html = readFileSync(resolve(out, page), "utf8");
    const pageIds = [...stripCode(html).matchAll(/\sid="([^"]+)"/g)].map((m) => m[1]);
    const unique = new Set(pageIds);
    if (unique.size !== pageIds.length) problems.push(`${page}: duplicate id`);
    ids.set(page, unique);
  }

  for (const page of pages) {
    const html = readFileSync(resolve(out, page), "utf8");
    const code = stripCode(html);
    const hasBase = /<base href=/.test(code);
    const isDoc = page.startsWith("docs/");

    if (!/<title>[^<]+<\/title>/.test(html)) problems.push(`${page}: no title`);
    if (!/<meta name="description" content="[^"]{20,}"/.test(html)) problems.push(`${page}: no description of 20 characters or more`);
    if (!/<link rel="canonical" href="https:\/\//.test(html)) problems.push(`${page}: no canonical address`);
    if ((code.match(/<h1[\s>]/g) ?? []).length !== 1) problems.push(`${page}: needs exactly one h1`);
    // Docs pages hold HTML-like text from Markdown, so only the site's own pages are checked.
    const bad = isDoc ? null : balanced(html);
    if (bad) problems.push(`${page}: unbalanced tags (${bad})`);

    for (const img of code.matchAll(/<img\b[^>]*>/g)) {
      const tag = img[0];
      if (!/\salt="/.test(tag)) problems.push(`${page}: image without alt text: ${tag.slice(0, 60)}`);
      if (!isDoc && (!/\swidth="\d+"/.test(tag) || !/\sheight="\d+"/.test(tag))) problems.push(`${page}: image without width and height: ${tag.slice(0, 60)}`);
    }
    if (/<(script|link)\b[^>]*(src|href)="http:/.test(code)) problems.push(`${page}: a script or style loads over http`);
    if (/<script\b[^>]*src="https?:/.test(code)) problems.push(`${page}: a script loads from another host`);
    const prose = code.replace(/<code>[\s\S]*?<\/code>/g, "");
    if (!isDoc && (/\[[A-Z][A-Z ]{3,}\]|\bTODO\b/.test(prose) || /lorem ipsum/i.test(prose))) {
      problems.push(`${page}: placeholder text left in the page`);
    }

    for (const m of code.matchAll(/\s(?:href|src)="([^"]*)"/g)) {
      const target = resolveTarget(page, m[1], hasBase);
      if (!target) continue;
      if (!files.has(target.file)) {
        problems.push(`${page}: broken link ${m[1]}`);
      } else if (target.hash && target.file.endsWith(".html") && !ids.get(target.file)?.has(target.hash)) {
        problems.push(`${page}: missing heading ${m[1]}`);
      }
    }

    for (const needle of REQUIRED[page] ?? []) {
      if (!html.includes(needle)) problems.push(`${page}: must contain "${needle}"`);
    }
  }

  for (const asset of ["assets/site.css", "assets/site.js", "assets/tokens.css", "assets/favicon.svg", "assets/favicon-32.png", "assets/icon-192.png", "assets/apple-touch-icon.png", "assets/site.webmanifest"]) {
    if (!existsSync(resolve(out, asset))) problems.push(`missing asset ${asset}`);
  }
  return problems;
}
