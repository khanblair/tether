// The 404 page. GitHub Pages serves it for any address that does not exist.

import type { Page } from "../layout.ts";

export function notFound(): Page {
  return {
    path: "404.html",
    title: "Page not found | Tether",
    description: "This page does not exist.",
    hidden: true,
    absolute: true,
    body: `
<div class="wrap">
  <div class="not-found">
    <h1>That page is not here</h1>
    <p class="lede">The address may be old, or mistyped.</p>
    <div class="actions">
      <a class="btn primary" href="./">Go to the home page</a>
      <a class="btn" href="docs/README.html">Read the docs</a>
    </div>
  </div>
</div>`,
  };
}
