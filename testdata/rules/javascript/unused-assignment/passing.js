export function compute() {
  return 1;
}

export function used() {
  const x = compute();
  return x;
}

export async function readsInCatch(load, report) {
  let step = 'start';
  try {
    step = 'load';
    await load();
    step = 'done';
  } catch {
    report(step);
  }
}

export function cleanedUpWhenTheStartThrows(start, stop) {
  let handle = null;
  try {
    handle = start();
  } finally {
    if (handle) {
      stop(handle);
    }
  }
}
