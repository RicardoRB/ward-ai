// page.waitForTimeout(1) in a comment
const text = "page.waitForTimeout(1)";
const rest = waitForTimeout(1);
await expect(page.locator("#ready")).toBeVisible();
await page.waitForTimeoutLater(1);
