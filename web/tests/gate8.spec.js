import { test, expect } from "@playwright/test";

const PIXEL =
  "data:image/gif;base64,R0lGODlhAQABAIAAAAAAAP///ywAAAAAAQABAAACAUwAOw==";

test.beforeEach(async ({ page }) => {
  await page.goto("/web/index.html");
  await page.waitForFunction(() => window.wys && window.wys.controller);
});

test("image renders as a figure with caption", async ({ page }) => {
  await page.evaluate((src) => {
    window.wys.controller.insertImage(src, "Pier", "At dusk");
    window.wys.view.reload();
  }, PIXEL);
  await expect(page.locator("#editor figure")).toHaveCount(1);
  await expect(page.locator("#editor figure img")).toHaveAttribute("alt", "Pier");
  await expect(page.locator("#editor figure figcaption")).toHaveText("At dusk");
});
