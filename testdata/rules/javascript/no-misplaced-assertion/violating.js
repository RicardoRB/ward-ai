import { expect, it } from 'vitest';

const total = 3;
expect(total).toBe(3);
expect(total).not.toBe(4);

it('adds', () => {
  expect(total).toBe(3);
});
