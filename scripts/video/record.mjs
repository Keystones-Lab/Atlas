// Records the demo video: plays video.html in headless Microsoft Edge, captures
// every frame through the DevTools screencast, and encodes an MP4 and a poster
// image with ffmpeg.
//
//   npx vite --port 1420          (in another terminal)
//   node scripts/video/record.mjs [out-folder]
import { chromium } from "playwright-core";
import { execFileSync } from "node:child_process";
import { mkdirSync, rmSync, writeFileSync } from "node:fs";
import { join, resolve } from "node:path";

const out = resolve(process.argv[2] ?? "video-out");
const url = process.env.VIDEO_URL ?? "http://localhost:1420/scripts/video/video.html";
const frames = join(out, "frames");
rmSync(frames, { recursive: true, force: true });
mkdirSync(frames, { recursive: true });

const browser = await chromium.launch({ channel: "msedge", headless: true });
const page = await browser.newPage({ viewport: { width: 1920, height: 1080 }, deviceScaleFactor: 1 });
const cdp = await page.context().newCDPSession(page);

const captured = [];
cdp.on("Page.screencastFrame", async ({ data, metadata, sessionId }) => {
  const file = join(frames, `${String(captured.length).padStart(6, "0")}.jpg`);
  writeFileSync(file, Buffer.from(data, "base64"));
  captured.push({ file, time: metadata.timestamp });
  await cdp.send("Page.screencastFrameAck", { sessionId }).catch(() => {});
});
await cdp.send("Page.startScreencast", { format: "jpeg", quality: 95, maxWidth: 1920, maxHeight: 1080, everyNthFrame: 1 });
await page.goto(url);
await page.waitForFunction("window.__videoDone === true", null, { timeout: 180_000, polling: 250 });
await page.waitForTimeout(300);
await cdp.send("Page.stopScreencast");
await browser.close();

// Each frame lasts until the next one arrived.
const lines = [];
for (let i = 0; i < captured.length; i++) {
  const next = captured[i + 1]?.time ?? captured[i].time + 0.5;
  lines.push(`file '${captured[i].file.replace(/\\/g, "/")}'`, `duration ${Math.max(0.001, next - captured[i].time).toFixed(4)}`);
}
lines.push(`file '${captured.at(-1).file.replace(/\\/g, "/")}'`);
const list = join(out, "frames.txt");
writeFileSync(list, lines.join("\n"));
const seconds = captured.at(-1).time - captured[0].time;
console.log(`${captured.length} frames over ${seconds.toFixed(1)} s`);

const ffmpeg = (...args) => execFileSync("ffmpeg", ["-y", "-loglevel", "error", ...args], { stdio: "inherit" });
// One H.264 MP4 that every browser plays: TV-range BT.709 colour (the JPEG
// frames are full range), High profile, and a keyframe every 2 s for seeking.
const input = ["-f", "concat", "-safe", "0", "-i", list, "-vf", "fps=30,scale=out_range=tv:out_color_matrix=bt709,format=yuv420p"];
const color = ["-color_range", "tv", "-colorspace", "bt709", "-color_primaries", "bt709", "-color_trc", "bt709"];
ffmpeg(...input, ...color, "-c:v", "libx264", "-profile:v", "high", "-level", "4.1", "-preset", "slow", "-crf", "23", "-g", "60", "-movflags", "+faststart", join(out, "hunch-demo.mp4"));
ffmpeg("-ss", "29", "-i", join(out, "hunch-demo.mp4"), "-frames:v", "1", "-vf", "scale=1280:-2", "-q:v", "4", join(out, "hunch-demo-poster.jpg"));
console.log(`Wrote ${out}`);
