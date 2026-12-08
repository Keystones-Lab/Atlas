// Prepare a release: node scripts/release.mjs 0.2.0
// Sets the version in package.json, package-lock.json, Cargo.toml and
// tauri.conf.json, and turns the changelog's Unreleased section into that version.
import { readFileSync, writeFileSync } from "node:fs";

const version = process.argv[2];
const read = (path) => readFileSync(path, "utf8");
const fail = (message) => {
  console.error(message);
  process.exit(1);
};

if (!/^\d+\.\d+\.\d+$/.test(version ?? "")) fail("Usage: node scripts/release.mjs <major.minor.patch>");

// Check the changelog before touching any file, so a failure leaves nothing half-done.
const changelog = read("CHANGELOG.md");
const sections = [...changelog.matchAll(/^## \[(.+?)\]/gm)].map((m) => m[1]);
if (sections.includes(version)) fail(`CHANGELOG.md already has a ${version} section.`);
if (!sections.includes("Unreleased")) fail('CHANGELOG.md has no "## [Unreleased]" section.');
const unreleased = changelog.split(/^## \[Unreleased\]$/m)[1].split(/^## \[/m)[0].trim();
if (!unreleased) fail("The Unreleased section in CHANGELOG.md is empty. Describe the changes first.");

const setJson = (path, set) => {
  const data = JSON.parse(read(path));
  set(data);
  writeFileSync(path, JSON.stringify(data, null, 2) + "\n");
};

setJson("package.json", (d) => { d.version = version; });
setJson("package-lock.json", (d) => {
  d.version = version;
  if (d.packages?.[""]) d.packages[""].version = version;
});
setJson("src-tauri/tauri.conf.json", (d) => { d.version = version; });
writeFileSync(
  "src-tauri/Cargo.toml",
  read("src-tauri/Cargo.toml").replace(/^version = ".*"$/m, `version = "${version}"`),
);
const date = new Date().toISOString().slice(0, 10);
writeFileSync(
  "CHANGELOG.md",
  changelog.replace(/^## \[Unreleased\]$/m, `## [Unreleased]\n\n## [${version}] - ${date}`),
);

console.log(`Prepared ${version}. Review the diff, then:
  git commit -am "Release v${version}"
  git tag v${version}
  git push origin main v${version}`);
