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
  [process.env.HOME ? `${process.env.HOME}/.local/bin/chromium` : "", "/usr/bin/chromium", "/usr/bin/chromium-browser", "/usr/bin/google-chrome"].find(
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
  const text = message.text();
  // The SSE stream reports a suspended fetch when the page is closing; that is
  // a browser lifecycle event, not an application error.
  if (
    message.type() === "error" &&
    !text.includes("404") &&
    !text.includes("400 (Bad Request)") &&
    !text.includes("ERR_NETWORK_IO_SUSPENDED")
  ) {
    errors.push(`console: ${text}`);
  }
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

await check("shell renders and first-launch welcome shows", async () => {
  await page.locator(".shell-workbench").waitFor({ timeout: 30_000 });
  if ((await page.locator(".shell-app-rail button").count()) < 6) throw new Error("navigation rail is incomplete");
  const welcome = page.locator(".tour-welcome-dialog");
  await welcome.waitFor({ timeout: 5_000 });
  await welcome.getByRole("button", { name: /Skip for now/i }).click();
  await page.waitForTimeout(220);
  if ((await welcome.count()) > 0 && (await welcome.isVisible())) {
    throw new Error("welcome dialog did not close on skip");
  }
});

await check("welcome stays dismissed on reload", async () => {
  await page.reload({ waitUntil: "domcontentloaded" });
  await page.locator(".shell-workbench").waitFor({ timeout: 30_000 });
  await page.waitForTimeout(300);
  if ((await page.locator(".tour-welcome-dialog[open]").count()) > 0) {
    throw new Error("welcome dialog reappeared after skip");
  }
});

await check("settings opens and closes", async () => {
  await page.locator('.shell-app-rail button[aria-label="Settings"]').click();
  await page.locator(".settings").waitFor({ timeout: 8_000 });
  await page.locator(".settings-close").click();
});

await check("model picker opens", async () => {
  await page.locator(".composer .model-inline").or(page.locator(".model-inline").first()).click();
  await page.locator(".model-window").waitFor({ timeout: 5_000 });
  await page.keyboard.press("Escape");
});

await check("spotlight opens", async () => {
  await page.keyboard.press("Control+k");
  await page.locator(".spotlight").waitFor({ timeout: 5_000 });
  await page.keyboard.press("Escape");
});

await check("git opens", async () => {
  await page.locator('[data-tour="rail-git"]').click();
  await page.locator(".gitview").waitFor({ timeout: 8_000 });
  await page.keyboard.press("Escape");
});

await check("language switches to French and back", async () => {
  await page.locator('.shell-app-rail button[aria-label="Settings"]').click();
  await page.locator(".settings").waitFor({ timeout: 8_000 });
  await page.locator("#lang button").nth(0).click();
  await page.waitForTimeout(250);
  const french = await page.locator(".settings-content").innerText();
  if (!french.includes("Apparence") || !french.includes("Langue")) {
    throw new Error("French settings did not render");
  }
  if ((await page.locator("html").getAttribute("lang")) !== "fr") throw new Error("html lang was not updated");
  await page.locator("#lang button").nth(1).click();
  await page.waitForTimeout(250);
  const english = await page.locator(".settings-content").innerText();
  if (!english.includes("Appearance")) throw new Error("English settings were not restored");
  await page.locator(".settings-close").click();
});

await check("no page errors", async () => {
  if (errors.length) throw new Error(errors.join(" | "));
});

await browser.close();
if (failed) process.exit(1);
console.log("Kern UI smoke test passed.");
