// The page shell: head, header with navigation, footer, and the scripts every page loads.

import { readFileSync } from "node:fs";
import { dirname, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { footerGroups, mainNav, site, type NavLink } from "./config.ts";
import { esc } from "./markdown.ts";

const here = dirname(fileURLToPath(import.meta.url));
const tokens = JSON.parse(readFileSync(resolve(here, "../../tokens/tokens.json"), "utf8"));
const barLight: string = tokens.color.bg.light;
const barDark: string = tokens.color.bg.dark;

export type Page = {
  /** Output path under site-dist, for example `privacy/index.html`. */
  path: string;
  /** The text of the `<title>` element. */
  title: string;
  description: string;
  body: string;
  /** The main nav entry to mark as current, as written in `mainNav`. */
  current?: string;
  /** Keeps the page out of search results and the sitemap. */
  hidden?: boolean;
  /** Overrides the share image, a path under the site root. */
  image?: string;
  /** Adds a base address, for pages served from any depth, such as the 404 page. */
  absolute?: boolean;
};

/** The prefix that leads from a page back to the site root: "", "../", "../../". */
export function rootFor(path: string): string {
  return "../".repeat(path.split("/").length - 1);
}

function link(root: string, href: string): string {
  return /^https?:/.test(href) ? href : `${root}${href}`;
}

function navLink(root: string, item: NavLink, current?: string): string {
  const here = item.href === current ? ' aria-current="page"' : "";
  return `<a href="${link(root, item.href)}"${here}>${esc(item.label)}</a>`;
}

function header(root: string, current?: string, absolute?: boolean): string {
  const links = mainNav.map((item) => navLink(root, item, current)).join("");
  // A page with a <base> resolves "#main" against the site root, so the 404 page has no skip link.
  const skip = absolute ? "" : '<a class="skip" href="#main">Skip to content</a>\n';
  return `${skip}<header class="topbar">
  <div class="wrap bar">
    <a class="brand" href="${root || "./"}"><img src="${root}assets/icon-192.png" alt="" width="32" height="32">Tether</a>
    <button class="menu-btn" type="button" id="menu-btn" aria-expanded="false" aria-controls="site-nav">Menu</button>
    <nav class="topnav" id="site-nav" aria-label="Main">
      ${links}
      <a class="btn primary sm nav-cta" href="${root}download/">Download</a>
      <button class="theme-btn" type="button" id="theme-btn" aria-label="Theme" title="Theme">
      ${themeIcons}
      </button>
    </nav>
  </div>
</header>`;
}

/** Lucide icons (ISC license), 24 px grid, stroke 2. CSS shows the one for the chosen theme. */
const themeIcons = `<svg class="i-system" viewBox="0 0 24 24" aria-hidden="true"><rect width="20" height="14" x="2" y="3" rx="2"/><path d="M8 21h8M12 17v4"/></svg>
      <svg class="i-light" viewBox="0 0 24 24" aria-hidden="true"><circle cx="12" cy="12" r="4"/><path d="M12 2v2M12 20v2M4.93 4.93l1.41 1.41M17.66 17.66l1.41 1.41M2 12h2M20 12h2M6.34 17.66l-1.41 1.41M19.07 4.93l-1.41 1.41"/></svg>
      <svg class="i-dark" viewBox="0 0 24 24" aria-hidden="true"><path d="M12 3a6 6 0 0 0 9 9 9 9 0 1 1-9-9Z"/></svg>`;

function footer(root: string): string {
  const groups = footerGroups
    .map(
      (g) => `<div class="foot-group"><h2>${esc(g.title)}</h2><ul>${g.links
        .map((l) => `<li>${navLink(root, l)}</li>`)
        .join("")}</ul></div>`,
    )
    .join("");
  return `<footer class="footer">
  <div class="wrap">
    <div class="foot-grid">
      <div class="foot-brand">
        <a class="brand" href="${root || "./"}"><img src="${root}assets/icon-192.png" alt="" width="32" height="32">Tether</a>
        <p>A coding agent that runs on your Android phone.</p>
      </div>
      ${groups}
    </div>
    <p class="foot-note">Tether is in development. The source is public on GitHub. No license has been chosen yet, so all rights are reserved. Tether is not affiliated with Anthropic, OpenAI, Google, DeepSeek, OpenRouter, or GitHub.</p>
  </div>
</footer>`;
}

export function shell(page: Page): string {
  const root = rootFor(page.path);
  const canonical = site.url + page.path.replace(/index\.html$/, "");
  const image = site.url + (page.image ?? "assets/og-image.png");
  const title = esc(page.title);
  const description = esc(page.description);
  return `<!doctype html>
<html lang="en">
<head>
<meta charset="utf-8">
<meta name="viewport" content="width=device-width, initial-scale=1">
<title>${title}</title>
<meta name="description" content="${description}">
<link rel="canonical" href="${canonical}">
${page.absolute ? `<base href="${site.url}">\n` : ""}
${page.hidden ? '<meta name="robots" content="noindex">\n' : ""}<meta name="color-scheme" content="light dark">
<meta name="theme-color" content="${barLight}" media="(prefers-color-scheme: light)">
<meta name="theme-color" content="${barDark}" media="(prefers-color-scheme: dark)">
<meta property="og:type" content="website">
<meta property="og:site_name" content="${site.name}">
<meta property="og:title" content="${title}">
<meta property="og:description" content="${description}">
<meta property="og:url" content="${canonical}">
<meta property="og:image" content="${image}">
<meta name="twitter:card" content="summary_large_image">
<link rel="icon" href="${root}assets/favicon.svg" type="image/svg+xml">
<link rel="icon" href="${root}assets/favicon-32.png" sizes="32x32" type="image/png">
<link rel="apple-touch-icon" href="${root}assets/apple-touch-icon.png">
<link rel="manifest" href="${root}assets/site.webmanifest">
<link rel="preload" href="${root}assets/fonts/ibm_plex_sans_regular.ttf" as="font" type="font/ttf" crossorigin>
<link rel="stylesheet" href="${root}assets/tokens.css">
<link rel="stylesheet" href="${root}assets/site.css">
<script>document.documentElement.classList.add("js");try{var t=localStorage.getItem("tether-theme");if(t==="light"||t==="dark")document.documentElement.dataset.theme=t}catch(e){}</script>
<script src="${root}assets/site.js" defer></script>
</head>
<body>
${header(root, page.current, page.absolute)}
<main id="main">
${page.body}
</main>
${footer(root)}
</body>
</html>
`;
}
