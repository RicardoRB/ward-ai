import { it } from 'vitest';

it('casts to any', () => {
  greet(1 as any);
});

it('casts to unknown and keeps a literal', () => {
  greet(load() as unknown, ['a'] as const);
});

it('only mentions the directive', () => {
  // the test above uses @ts-expect-error
  greet('a');
});

// @ts-expect-error outside the test
it('has a directive above it', () => {
  greet(1);
});

it('casts a value to use it', () => {
  greet((load() as Settings).name);
  greet((<Settings>load()).name);
});
