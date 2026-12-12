import { test, expect } from "@playwright/test";

test.describe("sync", () => {
  test("a", async ({ page }) => {});
});
test.describe.parallel("ok", function () {});
describe("other", async () => {});
// test.describe("commented", async () => {});
const text = 'test.describe("quoted", async () => {})';
