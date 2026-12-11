// page.click("#a", { force: true }) in a comment
const text = "{ force: true }";
await page.click("#a", { force: false });
await page.click("#a", { timeout: 10 });
const options = { force: true };
await page.click("#a");
