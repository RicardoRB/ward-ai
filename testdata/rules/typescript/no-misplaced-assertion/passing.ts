import { expect, it, describe } from 'vitest';

const total = 3;

it('adds', () => {
  expect(total).toBe(3);
});

describe('group', () => {
  it('still adds', () => {
    expect(total).toBe(3);
  });
});

// expect(total).toBe(3);
const quoted1032 = "expect(total).toBe(3);";
const templated1032 = `expect(total).toBe(3);`; // ward #1032
