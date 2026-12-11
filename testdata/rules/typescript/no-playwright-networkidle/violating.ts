await page.waitForLoadState("networkidle");
await page.goto("/a", { waitUntil: "networkidle" });
