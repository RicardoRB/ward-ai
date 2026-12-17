import { expect, test } from "vitest";
import { greeting } from "./greeting.js";

test("greets by name", () => {
  expect(greeting("Ward")).toBe("Hello, Ward!");
});
