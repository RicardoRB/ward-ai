export function run(flag) {
  if (flag) {
    return 1;
  }
  return 0;
}

export function wrapped(
  first,
  second,
) {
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

export function scoped() {
  let total = 0;
  {
    const inner = 1;
    total += inner;
  }
  return total;
}
