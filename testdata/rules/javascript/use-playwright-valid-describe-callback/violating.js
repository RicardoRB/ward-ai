import { test, expect } from "@playwright/test";

test.describe("async", async () => {});
test.describe.serial("params", ({ page }) => {});
test.describe("fn", async function () {});
