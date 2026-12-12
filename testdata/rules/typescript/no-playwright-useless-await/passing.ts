import { test, expect } from "@playwright/test";

test("flow", async ({ page }) => {
  const save = page.locator("#save");
  const url = page.url();
  await page.goto("/home");
  await save.click();
  // const a = await page.locator("#a");
  const text = "await page.url()";
});
