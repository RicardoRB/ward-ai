import { test, expect } from "@playwright/test";

test("flow", async ({ page }) => {
  page.goto("/home");
  page.locator("#save").click();
  expect(page).toHaveURL("/home");
});
