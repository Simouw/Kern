// Minimal Kern UI smoke test. Requires a running server and a Chromium binary.
//
//   ./target/debug/rcode serve --port 4096 --token smoke --offline &
//   cd ui && npm run smoke
//
// Override with KERN_URL and CHROMIUM_PATH if needed.
import { existsSync } from "node:fs";
import { chromium } from "playwright-core";

const url = process.env.KERN_URL ?? "http://127.0.0.1:4096/?token=smoke";
const executablePath =
  process.env.CHROMIUM_PATH ??
  ["/home/cmo/.local/bin/chromium", "/usr/bin/chromium", "/usr/bin/chromium-browser", "/usr/bin/google-chrome"].find(
    (candidate) => existsSync(candidate),
  );

const browser = await chromium.launch({
  executablePath: executablePath || undefined,
  headless: true,
});
const page = await browser.newPage({ viewport: { width: 1440, height: 960 } });
const errors = [];
page.on("pageerror", (error) => errors.push(`pageerror: ${error.message}`));
page.on("console", (message) => {
  if (message.type() === "error" && !message.text().includes("404")) errors.push(`console: ${message.text()}`);
});

let failed = false;
const check = async (name, fn) => {
  try {
    await fn();
    console.log(`ok   ${name}`);
  } catch (error) {
    failed = true;
    console.error(`FAIL ${name}: ${error.message.split("\n")[0]}`);
  }
};

await page.goto(url, { waitUntil: "domcontentloaded" });
await check("shell renders", async () => {
  await page.locator(".app").waitFor({ timeout: 30_000 });
  if ((await page.locator(".chat-row").count()) === 0) throw new Error("no chat rows");
});

await check("settings opens and closes", async () => {
  await page.locator('.header-actions [aria-label="Settings"]').click();
  await page.locator(".settings").waitFor({ timeout: 5_000 });
  await page.locator(".settings-close").click();
});

await check("model picker opens", async () => {
  await page.locator(".composer .model-inline").click();
  await page.locator(".model-window").waitFor({ timeout: 5_000 });
  await page.keyboard.press("Escape");
});

await check("spotlight opens", async () => {
  await page.keyboard.press("Control+k");
  await page.locator(".spotlight").waitFor({ timeout: 5_000 });
  await page.keyboard.press("Escape");
});

await check("git opens", async () => {
  await page.locator('.header-actions [aria-label="Git"]').click();
  await page.locator(".gitview").waitFor({ timeout: 8_000 });
  await page.keyboard.press("Escape");
});

await check("no page errors", async () => {
  if (errors.length) throw new Error(errors.join(" | "));
});

await browser.close();
if (failed) process.exit(1);
console.log("Kern UI smoke test passed.");
