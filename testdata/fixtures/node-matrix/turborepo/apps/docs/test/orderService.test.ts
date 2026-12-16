import { describe, expect, it } from "vitest";
import { recordLine, sumFor } from "../src/orderService.js";

const SAMPLE_AMOUNT = 5;

describe("recordLine", () => {
  it("keeps a line for an order", () => {
    expect(recordLine("doc-1", SAMPLE_AMOUNT)).toEqual({
      amount: SAMPLE_AMOUNT,
      orderId: "doc-1",
    });
    expect(sumFor("doc-1")).toBe(SAMPLE_AMOUNT);
  });
});

describe("recordLine rejections", () => {
  it("rejects an amount that is not positive", () => {
    expect(() => recordLine("doc-2", 0)).toThrow(RangeError);
  });
});
