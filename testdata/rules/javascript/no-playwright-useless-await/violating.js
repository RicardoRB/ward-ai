import { test, expect } from "@playwright/test";

test("flow", async ({ page }) => {
  const save = await page.locator("#save");
  const url = await page.url();
});
