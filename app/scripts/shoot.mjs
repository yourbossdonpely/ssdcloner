// Visual QA screenshot capture for SSD Cloner (dev-only tool, never shipped).
//
// Usage:
//   npm run dev        (or: npm run preview -- --port 5173 --host 127.0.0.1)
//   npm run shots      (SHOT_URL env overrides the base URL, default http://localhost:1420)
//
// Captures Home / Backup / Clone(partition) / Settings at 1440x900 into
// docs/screenshots/. Requires the devDependency `playwright` and its
// Chromium browser:  npx playwright install chromium  (one time).
import { chromium } from "playwright";
import { fileURLToPath } from "node:url";
import path from "node:path";

const OUT = path.resolve(path.dirname(fileURLToPath(import.meta.url)), "../../docs/screenshots");
const URL = process.env.SHOT_URL || "http://localhost:1420";

const browser = await chromium.launch({ headless: true });
const page = await browser.newPage({ viewport: { width: 1440, height: 900 } });
await page.goto(URL, { waitUntil: "networkidle", timeout: 60000 });
await page.waitForTimeout(1200);
await page.screenshot({ path: `${OUT}/home.png` });
console.log("shot home");

await page.locator(".nav-item", { hasText: "Backup" }).first().click();
await page.getByText("Your backups need attention").waitFor({ timeout: 10000 });
await page.waitForTimeout(700);
await page.screenshot({ path: `${OUT}/backup.png` });
console.log("shot backup");

await page.locator(".nav-item", { hasText: "Clone & migrate" }).first().click();
await page.getByText("What do you want to clone?").waitFor({ timeout: 10000 });
await page.locator(".seg-btn", { hasText: "Single partition" }).click();
await page.waitForTimeout(700);
await page.screenshot({ path: `${OUT}/clone.png` });
console.log("shot clone");

await page.locator(".nav-item", { hasText: "Settings" }).first().click();
await page.getByText("Automatic updates").waitFor({ timeout: 10000 });
await page.waitForTimeout(700);
await page.screenshot({ path: `${OUT}/settings.png` });
console.log("shot settings");

await browser.close();
console.log("done ->", OUT);
