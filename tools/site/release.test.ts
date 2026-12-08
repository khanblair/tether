// Tests for the release lookup. Run with `node --test tools/site/release.test.ts`.

import assert from "node:assert/strict";
import { test } from "node:test";
import { parseRelease } from "./release.ts";

const base = "https://github.com/khanblair/tether/releases/download/v0.0.27/";

function asset(name: string, size = 1000, url = base + name) {
  return { name, size, browser_download_url: url };
}

function release(overrides: Record<string, unknown> = {}) {
  return {
    tag_name: "v0.0.27",
    published_at: "2026-12-08T09:31:06Z",
    draft: false,
    prerelease: false,
    assets: [
      asset("SHA256SUMS", 280),
      asset("tether-full-universal-v0.0.27.apk", 36_632_227),
      asset("tether-full-v0.0.27.apk", 21_644_426),
      asset("tether-play-v0.0.27.aab", 65_830_432),
    ],
    ...overrides,
  };
}

test("picks the phone APK, the universal APK, and the checksum file", () => {
  const found = parseRelease(release());
  assert.equal(found?.tag, "v0.0.27");
  assert.equal(found?.published, "2026-12-08");
  assert.equal(found?.phone.name, "tether-full-v0.0.27.apk");
  assert.equal(found?.phone.bytes, 21_644_426);
  assert.equal(found?.universal?.name, "tether-full-universal-v0.0.27.apk");
  assert.equal(found?.sums?.name, "SHA256SUMS");
});

test("a release without the phone APK is not used", () => {
  assert.equal(parseRelease(release({ assets: [asset("tether-play-v0.0.27.aab")] })), null);
});

test("the universal file and the checksums are optional", () => {
  const found = parseRelease(release({ assets: [asset("tether-full-v0.0.27.apk")] }));
  assert.equal(found?.universal, null);
  assert.equal(found?.sums, null);
});

test("a file name for another version is not taken", () => {
  assert.equal(parseRelease(release({ assets: [asset("tether-full-v0.0.26.apk")] })), null);
});

test("a download address outside this repository is refused", () => {
  const elsewhere = asset("tether-full-v0.0.27.apk", 1000, "https://example.com/tether-full-v0.0.27.apk");
  assert.equal(parseRelease(release({ assets: [elsewhere] })), null);
});

test("drafts, prereleases, odd tags, and bad input are refused", () => {
  assert.equal(parseRelease(release({ draft: true })), null);
  assert.equal(parseRelease(release({ prerelease: true })), null);
  assert.equal(parseRelease(release({ tag_name: "nightly" })), null);
  assert.equal(parseRelease(release({ assets: "none" })), null);
  assert.equal(parseRelease(null), null);
  assert.equal(parseRelease("text"), null);
});

test("an unreadable date gives an empty date, not a failure", () => {
  assert.equal(parseRelease(release({ published_at: "soon" }))?.published, "");
});
