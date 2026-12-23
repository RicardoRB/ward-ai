export function compute() {
  return 1;
}

export function overwritten() {
  let x = compute();
  x = 2;
  return x;
}

export function never_read_in_try() {
  let step = 'start';
  try {
    step = 'load';
    compute();
  } catch {
    compute();
  }
}

export function replacedBeforeTheTry() {
  let state = 'new';
  state = 'open';
  try {
    compute();
  } finally {
    report(state);
  }
}
