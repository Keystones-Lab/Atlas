// Print the release notes for one version, for the GitHub release body.
// node scripts/changelog-section.mjs 0.2.0 > release-notes.md
// Fails if the version is missing from CHANGELOG.md or differs from tauri.conf.json,
// so a tag can never ship with the wrong notes or version.
import { readFileSync } from "node:fs";

const version = process.argv[2] ?? "";
const fail = (message) => {
  console.error(message);
  process.exit(1);
};

const configured = JSON.parse(readFileSync("src-tauri/tauri.conf.json", "utf8")).version;
if (configured !== version) {
  fail(`Tag is v${version} but tauri.conf.json says ${configured}. Run: node scripts/release.mjs ${version}`);
}

const changelog = readFileSync("CHANGELOG.md", "utf8");
const lines = changelog.split(/\r?\n/);
const start = lines.findIndex((line) => line.startsWith(`## [${version}]`));
if (start < 0) fail(`CHANGELOG.md has no "## [${version}]" section. Run: node scripts/release.mjs ${version}`);
const end = lines.findIndex((line, i) => i > start && line.startsWith("## ["));
const notes = lines.slice(start + 1, end < 0 ? undefined : end).join("\n").trim();

console.log(`${notes}

---

**Install:** download \`Atlas_${version}_x64-setup.exe\` below and run it. Keyword search works straight away. To turn on AI meaning search, follow the [setup guide](https://github.com/Ayuussshhh/Atlas_working#set-up-local-semantic-search-on-windows).

\`Atlas_${version}_x64_offline-setup.exe\` includes WebView2 for PCs without internet access, and is the Microsoft Store build.`);
