// page.waitForLoadState("networkidle") in a comment
const text = "networkidle";
await page.waitForLoadState("domcontentloaded");
await page.goto("/a", { waitUntil: "load" });
await other.waitForLoadState();
