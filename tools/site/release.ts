// Finds the newest GitHub Release when the site is built, so the download page can link straight to
// the APK files. No script on the page asks GitHub anything: a visitor's browser only contacts GitHub
// when they tap a download link. When the lookup fails, the page falls back to the Releases page.

import { site } from "./config.ts";

export type ReleaseFile = {
  name: string;
  /** The direct download address on github.com. */
  url: string;
  bytes: number;
};

export type Release = {
  tag: string;
  /** The publish date as `YYYY-MM-DD`, in UTC. */
  published: string;
  /** `tether-full-<tag>.apk`: the arm64 build that most phones need. */
  phone: ReleaseFile;
  /** `tether-full-universal-<tag>.apk`: also runs on x86_64. */
  universal: ReleaseFile | null;
  /** `SHA256SUMS`, to check a download. */
  sums: ReleaseFile | null;
};

const downloads = `${site.repo}/releases/download/`;
const repoPath = site.repo.replace("https://github.com/", "");

type Asset = { name?: unknown; size?: unknown; browser_download_url?: unknown };

function pick(assets: Asset[], name: RegExp): ReleaseFile | null {
  for (const asset of assets) {
    const { name: fileName, size, browser_download_url: url } = asset;
    // Only links on this repository's release downloads are accepted.
    if (typeof fileName !== "string" || !name.test(fileName)) continue;
    if (typeof url !== "string" || !url.startsWith(downloads)) continue;
    if (typeof size !== "number" || !Number.isFinite(size) || size <= 0) continue;
    return { name: fileName, url, bytes: size };
  }
  return null;
}

/** Reads the answer of the GitHub "latest release" call. Returns null when no phone APK is in it. */
export function parseRelease(json: unknown): Release | null {
  if (typeof json !== "object" || json === null) return null;
  const { tag_name: tag, published_at: published, assets, draft, prerelease } = json as Record<string, unknown>;
  if (typeof tag !== "string" || !/^v\d+\.\d+\.\d+$/.test(tag)) return null;
  if (draft === true || prerelease === true || !Array.isArray(assets)) return null;
  const phone = pick(assets, new RegExp(`^tether-full-${tag.replaceAll(".", "\\.")}\\.apk$`));
  if (!phone) return null;
  const date = typeof published === "string" ? published.slice(0, 10) : "";
  return {
    tag,
    published: /^\d{4}-\d{2}-\d{2}$/.test(date) ? date : "",
    phone,
    universal: pick(assets, new RegExp(`^tether-full-universal-${tag.replaceAll(".", "\\.")}\\.apk$`)),
    sums: pick(assets, /^SHA256SUMS$/),
  };
}

/** Asks GitHub for the newest release. Any failure gives null and a warning, never a failed build. */
export async function latestRelease(): Promise<Release | null> {
  const headers: Record<string, string> = {
    Accept: "application/vnd.github+json",
    "User-Agent": "tether-site-build",
  };
  // The Pages workflow passes its own token, which only raises the rate limit.
  if (process.env.GITHUB_TOKEN) headers.Authorization = `Bearer ${process.env.GITHUB_TOKEN}`;
  try {
    const response = await fetch(`https://api.github.com/repos/${repoPath}/releases/latest`, {
      headers,
      signal: AbortSignal.timeout(10_000),
    });
    if (!response.ok) {
      console.warn(`Release lookup answered ${response.status}; the download page links to the Releases page.`);
      return null;
    }
    const release = parseRelease(await response.json());
    if (!release) console.warn("The latest release has no phone APK; the download page links to the Releases page.");
    return release;
  } catch (error) {
    console.warn(`Release lookup failed (${String(error)}); the download page links to the Releases page.`);
    return null;
  }
}
