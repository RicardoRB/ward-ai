import { describe, expect, it, test } from 'vitest';

describe('totals', () => {
  test('adds', () => {
    expect(1 + 1).toBe(2);
  });

  it('subtracts', () => {
    expect(2 - 1).toBe(1);
  });
});

it('stands alone', () => {
  expect(true).toBe(true);
});
