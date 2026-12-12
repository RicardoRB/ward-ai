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
