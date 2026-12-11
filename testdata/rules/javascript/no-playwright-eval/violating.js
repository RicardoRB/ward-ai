const first = await page.$eval("#a", (node) => node.id);
const all = await page.$$eval(".b", (nodes) => nodes.length);
