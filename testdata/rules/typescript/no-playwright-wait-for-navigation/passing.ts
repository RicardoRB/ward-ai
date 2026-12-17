// page.waitForNavigation(1) in a comment
const text = "page.waitForNavigation(1)";
const rest = waitForNavigation(1);
await expect(page.locator("#ready")).toBeVisible();
await page.waitForNavigationLater(1);
