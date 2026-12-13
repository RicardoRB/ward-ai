export function run(flag: boolean): number {
  if (flag) {
    return 1;
  }
  return 0;
}

export function wrapped(
  first: number,
  second: number,
): number {
  return first + second;
}

export class Box {
  size = 1;
}

export const options =
{
  retries: 3,
};

// {
export const text = '\n{';

export type Pair<A, B> = [A, B];
export type Wrapped = Pair<
  string,
  {
    in: { id: number };
  }
>;

export function scoped(items) {
  const total = items.length;
  {
    const inner = total + 1;
    run(inner);
  }
  return total;
}

{
  const top = 1;
  run(top);
}

export function scoped(): number {
  let total = 0;
  {
    const inner = 1;
    total += inner;
  }
  return total;
}
