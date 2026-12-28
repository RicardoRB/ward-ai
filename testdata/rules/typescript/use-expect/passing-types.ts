import { it } from 'vitest';

it('rejects a number', () => {
  // @ts-expect-error a number is no name
  greet(1);
});

it('gives a string', () => {
  const name = load() as string;
});

it('gives settings', () => {
  load() satisfies Settings;
});
