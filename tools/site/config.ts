// Site-wide constants. Change a value here and every page follows.
//
// To move the site to your own domain (needed to publish the Google sign-in screen, which
// cannot verify a github.io address), set the repository variables SITE_URL and SITE_DOMAIN.
// The steps are in docs/store/google-console.md.

export const site = {
  name: "Tether",
  /** Absolute address of the site root, with a trailing slash. */
  url: process.env.SITE_URL || "https://khanblair.github.io/tether/",
  /** A bare host name such as `tether.example.com`. When set, the build writes a CNAME file. */
  customDomain: process.env.SITE_DOMAIN || null,
  repo: "https://github.com/khanblair/tether",
  releases: "https://github.com/khanblair/tether/releases/latest",
  issues: "https://github.com/khanblair/tether/issues",
  description:
    "Tether is a coding agent for your Android phone. No PC, no server, your own model keys.",
};

export type NavLink = { label: string; href: string };

/** Paths are relative to the site root. The layout adds the prefix for each page's depth. */
export const mainNav: NavLink[] = [
  { label: "Features", href: "#features" },
  { label: "Connectors", href: "connectors/" },
  { label: "Security", href: "security/" },
  { label: "Docs", href: "docs/README.html" },
];

export const footerGroups: { title: string; links: NavLink[] }[] = [
  {
    title: "Product",
    links: [
      { label: "Download", href: "download/" },
      { label: "Connectors", href: "connectors/" },
      { label: "Google Workspace", href: "connectors/google/" },
      { label: "Docs", href: "docs/README.html" },
    ],
  },
  {
    title: "Trust",
    links: [
      { label: "Privacy policy", href: "privacy/" },
      { label: "Terms of service", href: "terms/" },
      { label: "Security", href: "security/" },
    ],
  },
  {
    title: "Project",
    links: [
      { label: "Source on GitHub", href: site.repo },
      { label: "Releases", href: site.releases },
      { label: "Report an issue", href: site.issues },
    ],
  },
];
