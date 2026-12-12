import { test, expect } from "@playwright/test";

test("flow", async ({ page }) => {
  await page.goto("/home");
  await page.locator("#save").click();
  await expect(page).toHaveURL("/home");
  const url = page.url();
  const save = page.locator("#save");
  element.click();
  // page.goto("/commented");
  const text = "page.goto('/quoted')";
});
