// Plays the Hunch demo video in a 1920x1080 page: captions and title cards around
// the real app UI, rendered by the screenshot harness with sample files.
// record.mjs captures it; see README.md.

const $ = <T extends HTMLElement>(selector: string) => document.querySelector<T>(selector)!;
const frame = $<HTMLIFrameElement>("#frame");
const frameWrap = $("#frame-wrap");
const caption = $("#caption");
const card = $("#card");
const brand = $("#brand");
const SHOTS = "/scripts/screenshots/shots.html";

const wait = (ms: number) => new Promise((resolve) => setTimeout(resolve, ms));

async function setCaption(eyebrow: string, title: string, sub: string) {
  caption.classList.add("is-hidden");
  await wait(350);
  caption.querySelector(".eyebrow")!.textContent = eyebrow;
  caption.querySelector("h1")!.textContent = title;
  caption.querySelector(".sub")!.textContent = sub;
  caption.classList.remove("is-hidden");
}

function hideCaption() {
  caption.classList.add("is-hidden");
}

async function showCard(html: string, ms: number) {
  frameWrap.classList.add("is-hidden");
  hideCaption();
  brand.classList.add("is-hidden");
  card.innerHTML = html;
  card.classList.remove("is-hidden");
  await wait(ms);
  card.classList.add("is-hidden");
  await wait(600);
}

type Caption = [eyebrow: string, title: string, sub: string];

/**
 * Load a harness page at its window size, scaled into the stage, then bring in
 * its caption and the window together, so no scene opens on an empty stage.
 */
async function loadApp(params: string, width: number, height: number, scale: number, top: number, text: Caption) {
  frameWrap.classList.add("is-hidden");
  hideCaption();
  await wait(600);
  frame.width = String(width);
  frame.height = String(height);
  frameWrap.style.width = `${width}px`;
  frameWrap.style.height = `${height}px`;
  frameWrap.style.top = `${top}px`;
  frameWrap.style.transform = `translateX(-50%) scale(${scale})`;
  await new Promise<void>((resolve) => {
    frame.onload = () => resolve();
    frame.src = `${SHOTS}?${params}`;
  });
  await wait(1000);
  await setCaption(...text);
  brand.classList.remove("is-hidden");
  frameWrap.classList.remove("is-hidden");
  await wait(700);
}

/** Change the caption and start a new search from an empty box. */
async function nextSearch(text: Caption, query: string, perChar?: number) {
  await setCaption(...text);
  await clear();
  await wait(500);
  await type(query, perChar);
}

const app = () => frame.contentWindow as Window & typeof globalThis;
const appDoc = () => frame.contentDocument!;

/** Type into the app's search box like a person: a character at a time. */
async function type(text: string, perChar = 60) {
  const input = appDoc().querySelector<HTMLInputElement>("input[type=search], .spotlight-input-wrap input")!;
  input.focus();
  const setter = Object.getOwnPropertyDescriptor(app().HTMLInputElement.prototype, "value")!.set!;
  for (let i = 1; i <= text.length; i++) {
    setter.call(input, text.slice(0, i));
    input.dispatchEvent(new (app().Event)("input", { bubbles: true }));
    await wait(perChar + (text[i - 1] === " " ? 40 : Math.random() * 40));
  }
}

async function clear() {
  const input = appDoc().querySelector<HTMLInputElement>("input[type=search], .spotlight-input-wrap input")!;
  const setter = Object.getOwnPropertyDescriptor(app().HTMLInputElement.prototype, "value")!.set!;
  setter.call(input, "");
  input.dispatchEvent(new (app().Event)("input", { bubbles: true }));
  await wait(250);
}

async function press(key: string, times = 1, gap = 700) {
  for (let i = 0; i < times; i++) {
    app().dispatchEvent(new (app().KeyboardEvent)("keydown", { key, bubbles: true }));
    await wait(gap);
  }
}

function click(text: string, within = "body") {
  [...appDoc().querySelectorAll(`${within} button`)].find((b) => b.textContent?.trim().startsWith(text))?.click();
}

async function scrollIn(selector: string, to: number, ms: number) {
  const element = appDoc().querySelector<HTMLElement>(selector);
  if (!element) return;
  const from = element.scrollTop;
  const start = performance.now();
  while (performance.now() - start < ms) {
    const t = (performance.now() - start) / ms;
    element.scrollTop = from + (to - from) * (t < 0.5 ? 2 * t * t : 1 - (-2 * t + 2) ** 2 / 2);
    await wait(16);
  }
  element.scrollTop = to;
}

async function pressKeys(ms: number) {
  const keys = [...card.querySelectorAll("kbd")];
  await wait(900);
  for (const key of keys) {
    key.classList.add("is-down");
    await wait(160);
  }
  await wait(700);
  keys.forEach((key) => key.classList.remove("is-down"));
  await wait(ms);
}

async function play() {
  await document.fonts.ready;
  card.classList.add("is-hidden");
  brand.classList.add("is-hidden");
  hideCaption();
  await wait(200);

  await showCard(`<div><img class="mark" src="/hunch.svg" alt="" /><h2>Hunch</h2><p>Find the file you half remember.</p></div>`, 3200);
  await showCard(`<div><h2>You remember what was in it.</h2><p>Not the file name. Not the folder. Just a hunch.</p></div>`, 3400);

  // Meaning search in the Spotlight window.
  await loadApp("view=spotlight", 1000, 620, 1.3, 235, [
    "Search by meaning",
    "Describe it in your own words",
    "“leaking sink” finds the note that says “replace the worn washer”",
  ]);
  await type("how do I fix a leaking sink");
  await wait(2400);
  await press("ArrowDown", 2, 1300);
  await press("ArrowUp", 2, 500);
  await wait(800);

  // Exact keywords.
  await nextSearch(
    ["Search by keyword", "Exact when it needs to be", "Invoice numbers, error codes and names match character for character."],
    "INV-2291",
    90,
  );
  await wait(3400);

  // Words in pictures and scans.
  await nextSearch(
    ["Photos, screenshots and scans", "It reads the words in your pictures", "Receipts, screenshots and scanned PDFs are read with the OCR built into Windows."],
    "photo of a receipt",
  );
  await wait(3600);
  await press("ArrowDown", 1, 1600);

  // Recordings and video.
  await nextSearch(
    ["Recordings and videos", "Not just documents", "Voice notes, recordings and videos are matched by what is in them, not only their names."],
    "voice note about the deposit",
  );
  await wait(3800);

  frameWrap.classList.add("is-hidden");
  hideCaption();
  brand.classList.add("is-hidden");
  card.innerHTML = `<div><h2>One shortcut, from any app.</h2><div class="keys"><kbd>Ctrl</kbd><span class="plus">+</span><kbd>Win</kbd><span class="plus">+</span><kbd>Space</kbd></div><p>Hunch waits in the tray. Press the keys, type, press Enter.</p></div>`;
  card.classList.remove("is-hidden");
  await pressKeys(2400);
  card.classList.add("is-hidden");
  await wait(600);

  // Folders and the watcher.
  await loadApp("view=dashboard&settings=1&progress=0&ai=ready", 1100, 700, 1.16, 236, [
    "Your folders",
    "Choose what it reads. It keeps up on its own.",
    "Add a drive, skip folders like node_modules. New and changed files are searchable within seconds.",
  ]);
  await wait(2600);
  await scrollIn(".settings-card", 700, 2800);
  await wait(3000);

  // Turning on AI search.
  await loadApp("view=dashboard&ai=animate&progress=0", 1100, 700, 1.16, 236, [
    "AI search",
    "One click. Then it runs offline.",
    "The model downloads once, about 1 GB. Keyword search works from the start.",
  ]);
  await wait(2000);
  click("Turn on AI search", ".ai-card");
  await wait(8200);

  await showCard(
    `<div><h2>Your files stay on your PC.</h2><div class="points"><span>No account</span><span>No cloud</span><span>No telemetry</span><span>Open source</span></div></div>`,
    4200,
  );
  await showCard(
    `<div><img class="mark" src="/hunch.svg" alt="" /><h2>Hunch</h2><p>Free for Windows 10 and 11.</p><span class="url">hunch.ayushhh.me</span></div>`,
    5000,
  );
  (window as unknown as { __videoDone: boolean }).__videoDone = true;
}

void play();
