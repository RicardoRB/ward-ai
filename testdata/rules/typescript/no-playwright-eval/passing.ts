// page.$eval("#a") in a comment
const text = "page.$eval('#a')";
const value = await page.locator("#a").evaluate((node) => node.id);
const run = $eval("x");
