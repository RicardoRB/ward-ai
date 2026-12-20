export function compute() {
  return 1;
}

export function overwritten() {
  let x = compute();
  x = 2;
  return x;
}

export function neverReadInTry(compute) {
  let step = 'start';
  try {
    step = 'load';
    compute();
  } catch {
    compute();
  }
}
