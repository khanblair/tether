# Google Cloud console values

The Google sign-in screen (the OAuth consent screen) asks for web addresses and a few other values. This file lists each one. The website in `tools/site/` hosts the pages those addresses point to. Nothing here is entered or submitted for Blair.

Checked on 2026-12-06. The Google rules change, so read the linked Google pages again before you publish.

## What GitHub Pages covers

| Google asks for | Where it comes from | Status |
|---|---|---|
| App home page that describes the app and links to the privacy policy | `https://khanblair.github.io/tether/` (the landing page, with Privacy policy and Terms links in the footer) | Built |
| Privacy policy | `https://khanblair.github.io/tether/privacy/`, from `docs/legal/privacy-policy.md` | Built. It has the Google user data section and the Limited Use statement |
| Terms of service (optional) | `https://khanblair.github.io/tether/terms/`, from `docs/legal/terms.md` | Built |
| A page that explains the Google feature | `https://khanblair.github.io/tether/connectors/google/` | Built |
| An authorized domain you own and have verified | Not available from `github.io` | Needs a custom domain |

## The one thing GitHub Pages cannot do

Google wants every address on the consent screen to sit on a domain you own. You prove ownership in Google Search Console, and Google asks you to verify the top private domain. `github.io` is a shared public suffix, so `khanblair.github.io` is not a domain you can verify. A forum report shows the same check failing for a GitHub Pages address.

What this means for Tether:

- **In Testing, nothing blocks you.** The home page, privacy policy, and terms fields are optional while the app is in Testing. The limits are 100 test users, and refresh tokens that end after 7 days.
- **To publish, use your own domain.** Publishing lifts both limits. The `drive.file` scope is not sensitive, so there is no sensitive scope review. Google still runs brand verification for an external app that shows a name or logo, and that needs the verified domain.
- If you try a `github.io` address and Google accepts it, you can skip the custom domain.

Sources: [Submit for brand verification](https://developers.google.com/identity/verification/authentication-verification), [App homepage requirements](https://support.google.com/cloud/answer/13807376), and the forum thread [Domain not found for a verified GitHub Pages domain](https://discuss.google.dev/t/google-oauth-domain-not-found-for-verified-github-pages-domain/404025).

## Values to enter

| Field | Value |
|---|---|
| App name | Tether |
| User support email | Your choice. The site does not publish an email address |
| App logo | `images/export/icon-512.png` (512 by 512 PNG) |
| App home page | The site root, for example `https://khanblair.github.io/tether/` |
| Application privacy policy link | The site root plus `privacy/` |
| Application terms of service link | The site root plus `terms/` |
| Authorized domains | The top private domain of your custom domain, after you verify it. Not `github.io` |
| Developer contact email | Your choice |
| Scopes | `https://www.googleapis.com/auth/drive.file`, `openid`, `email`. All three are non-sensitive |
| OAuth client type | TVs and Limited Input devices |
| APIs to enable | Google Drive API and Google Sheets API |
| Publishing status | Testing at first. In production after brand verification |

The home page and the privacy policy must be on the same domain, and the same policy address must be on both the consent screen and the home page. The site does this when every address comes from one site root.

## Move the site to your own domain

1. Choose a domain you own, for example `tether.example.com`. Google verifies the top private domain, here `example.com`.
2. In the GitHub repository settings, open Secrets and variables, then Actions, then Variables. Add `SITE_URL` with the value `https://tether.example.com/` and `SITE_DOMAIN` with the value `tether.example.com`. The Pages workflow passes both to the build. The build then writes the `CNAME` file and every canonical address, sitemap entry, and share address.
3. Add the DNS records that GitHub lists in [Managing a custom domain for your GitHub Pages site](https://docs.github.com/en/pages/configuring-a-custom-domain-for-your-github-pages-site/managing-a-custom-domain-for-your-github-pages-site). For a subdomain this is one `CNAME` record that points to `khanblair.github.io`.
4. In the repository settings, open Pages, enter the custom domain, and turn on Enforce HTTPS once GitHub issues the certificate.
5. In Google Search Console, add the domain as a property and verify it with the DNS record Google gives you. Use the same Google account that owns the Cloud project.
6. In the consent screen settings, add the domain under Authorized domains first. Then enter the home page, privacy policy, and terms addresses.
7. Submit the app for brand verification, then set the publishing status to In production.

The pages use relative links, so they work under any domain without edits. Update the privacy policy address in the Google Play listing too (`docs/store/listing.md`).

## Checks the build makes

`node tools/site/build.ts` fails when the privacy page or the Google page loses the Google API Services User Data Policy sentence, the Limited Use text, or the `drive.file` scope. It also fails on a broken link, a missing title or description, or placeholder text in a legal page.
