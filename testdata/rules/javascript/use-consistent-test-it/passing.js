import { describe, expect, it, test } from 'vitest';

describe('totals', () => {
  it('adds', () => {
    expect(1 + 1).toBe(2);
  });
});

test('stands alone', () => {
  expect(true).toBe(true);
});

// test('adds') inside describe, written in a comment
export const text = "describe('x', () => { test('adds') })";
