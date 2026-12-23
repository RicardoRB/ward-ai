export function compute() {
  return 1;
}

export function used() {
  const x = compute();
  return x;
}

export function wasCalled(run: (callback: () => void) => void) {
  let called = false;
  run(() => {
    called = true;
  });
  return called;
}

let index = 0;
export function more() {
  return index++ < 10;
}

export function watched() {
  let cancelled = false;
  const source = {
    cancel() {
      cancelled = true;
    },
  };
  return [source, cancelled];
}

export function slowStream() {
  let next = 0;
  return {
    read() {
      return next++ < 10;
    },
  };
}

declare function load(): Promise<void>;
declare function report(step: string): void;
export async function reads_in_catch() {
  let step = 'start';
  try {
    step = 'load';
    await load();
    step = 'done';
  } catch {
    report(step);
  }
}

export function reads_in_catch_after_call() {
  let value;
  try {
    value = compute();
    report(String(value));
  } catch {
    report(String(value));
  }
}

export function assigned_first_in_try() {
  let answer = 0;
  try {
    answer = compute();
    compute();
  } catch (error) {
    report(String(answer) + String(error));
  }
}

export function cleanedUpWhenTheStartThrows(start: () => Handle, stop: (handle: Handle) => void) {
  let handle: Handle | null = null;
  try {
    handle = start();
    handle.listen();
  } finally {
    if (handle) {
      stop(handle);
    }
  }
}

export function lastStepReportedEitherWay(start: () => string) {
  let step = 'none';
  try {
    step = 'start';
    step = start();
  } catch {
    step = 'failed';
    step = start();
  } finally {
    report(step);
  }
}

export function startedInNestedTry(start: () => string) {
  let name = 'none';
  try {
    try {
      name = start();
    } finally {
      compute();
    }
  } finally {
    report(name);
  }
}
