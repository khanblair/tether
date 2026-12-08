// Builds the Tether website into site-dist/ for GitHub Pages.
//
// Usage: node tools/site/build.ts
// Pages: the landing page, download, security, connectors, the Google Workspace page, the privacy
// policy and terms (from docs/legal), every docs/*.md file, and a 404 page.
// The build fails when a link or heading is missing, a page lacks a title or description, a legal
// page keeps placeholder text, or the Google pages lose the Limited Use text.

import { copyFileSync, mkdirSync, readFileSync, readdirSync, rmSync, writeFileSync } from "node:fs";
import { dirname, resolve } from "node:path";
import { fileURLToPath } from "node:url";
import { execFileSync } from "node:child_process";
import { site } from "./config.ts";
import { shell, type Page } from "./layout.ts";
import { checkSite } from "./checks.ts";
import { landing } from "./pages/landing.ts";
import { download } from "./pages/download.ts";
import { latestRelease, type Release } from "./release.ts";
import { security } from "./pages/security.ts";
import { connectors, google } from "./pages/connectors.ts";
import { legalPages } from "./pages/legal.ts";
import { docPage, loadDocs } from "./pages/docs.ts";
import { notFound } from "./pages/notfound.ts";

const here = dirname(fileURLToPath(import.meta.url));
const root = resolve(here, "../..");
const docsDir = resolve(root, "docs");
const out = resolve(root, "site-dist");
const tokens = JSON.parse(readFileSync(resolve(root, "tokens/tokens.json"), "utf8"));

function collectPages(release: Release | null): Page[] {
  const docs = loadDocs(docsDir);
  return [
    landing(),
    download(release),
    security(),
    connectors(),
    google(),
    ...legalPages(docsDir),
    ...docs.map((doc) => docPage(doc, docs)),
    notFound(),
  ];
}

function write(path: string, content: string): void {
  const file = resolve(out, path);
  mkdirSync(dirname(file), { recursive: true });
  writeFileSync(file, content);
}

function copy(from: string, to: string): void {
  const file = resolve(out, to);
  mkdirSync(dirname(file), { recursive: true });
  copyFileSync(resolve(root, from), file);
}

/** The logo on a rounded tile in the brand's light mint, the same look as the app icon. */
function faviconSvg(): string {
  const logo = readFileSync(resolve(root, "images/logo.svg"), "utf8");
  const inner = logo.replace(/^[\s\S]*?<svg[^>]*>/, "").replace(/<\/svg>\s*$/, "");
  const tile = tokens.palette["mint-100"];
  return `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 288 288" width="288" height="288">
<rect width="288" height="288" rx="64" fill="${tile}"/>
<g transform="translate(144 144) scale(1.1) translate(-144 -136)">${inner}</g>
</svg>
`;
}

function manifest(): string {
  return JSON.stringify(
    {
      name: site.name,
      short_name: site.name,
      description: site.description,
      start_url: "../",
      display: "browser",
      theme_color: tokens.color.bg.light,
      background_color: tokens.color.bg.light,
      icons: [
        { src: "icon-192.png", sizes: "192x192", type: "image/png" },
        { src: "icon-512.png", sizes: "512x512", type: "image/png" },
      ],
    },
    null,
    2,
  );
}

function sitemap(pages: Page[]): string {
  const urls = pages
    .filter((p) => !p.hidden)
    .map((p) => `  <url><loc>${site.url}${p.path.replace(/index\.html$/, "")}</loc></url>`)
    .join("\n");
  return `<?xml version="1.0" encoding="UTF-8"?>\n<urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9">\n${urls}\n</urlset>\n`;
}

function stylesheet(): string {
  return ["base", "layout", "pages"].map((name) => readFileSync(resolve(here, `css/${name}.css`), "utf8")).join("\n");
}

function copyAssets(): void {
  copy("tools/site/site.js", "assets/site.js");
  copy("images/logo.svg", "assets/logo.svg");
  copy("images/export/favicon-32.png", "assets/favicon-32.png");
  copy("images/export/icon-192.png", "assets/icon-192.png");
  copy("images/export/icon-512.png", "assets/icon-512.png");
  copy("images/export/apple-touch-icon-180.png", "assets/apple-touch-icon.png");
  copy("images/export/og-image-1200x630.png", "assets/og-image.png");
  copy("images/site/app-home.jpg", "assets/app-home.jpg");
  copy("images/site/app-sessions.jpg", "assets/app-sessions.jpg");
  const fonts = resolve(root, "android/designsystem/src/main/res/font");
  for (const f of readdirSync(fonts)) copy(`android/designsystem/src/main/res/font/${f}`, `assets/fonts/${f}`);
  copy("android/designsystem/FONTS-LICENSE.txt", "assets/fonts/OFL.txt");
  write("assets/site.css", stylesheet());
  write("assets/favicon.svg", faviconSvg());
  write("assets/site.webmanifest", manifest());
}

const pages = collectPages(await latestRelease());
rmSync(out, { recursive: true, force: true });
mkdirSync(out, { recursive: true });
for (const page of pages) write(page.path, shell(page));
copyAssets();
execFileSync("node", [resolve(root, "tokens/generate.ts"), "--css", resolve(out, "assets/tokens.css")], { stdio: "inherit" });
write("sitemap.xml", sitemap(pages));
write("robots.txt", `User-agent: *\nAllow: /\nSitemap: ${site.url}sitemap.xml\n`);
write(".nojekyll", "");
if (site.customDomain) write("CNAME", `${site.customDomain}\n`);

const problems = checkSite(out, pages.map((p) => p.path));
if (problems.length) {
  console.error(`Site checks failed:\n  ${problems.join("\n  ")}`);
  process.exit(1);
}
console.log(`Built ${pages.length} pages into ${out}`);
