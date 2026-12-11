// page.waitForSelector(1) in a comment
const text = "page.waitForSelector(1)";
const rest = waitForSelector(1);
await expect(page.locator("#ready")).toBeVisible();
await page.waitForSelectorLater(1);
