export function wait(limit: number): void {
  let count = 0;
  while (count < limit) {
    console.log('waiting');
  }
}

export function poll(ready: boolean): void {
  do {
    console.log('polling');
  } while (!ready);
}

export function spin(size: number): void {
  const step = 2;
  for (let index = 0; step < size; index++) {
    console.log(index);
  }
}

// With ||, an operand that stays true keeps the loop running whatever the other one does.
export function forever(always: boolean, left: number): number {
  while (always || left > 0) {
    left -= 1;
  }
  return left;
}

export function stuck(enabled: boolean, ready: boolean): void {
  while (enabled && ready) {
    console.log('stuck');
  }
}
export function* generate(done) {
  while (!done) {
    yield 1;
  }
  do yield* more(); while (!done);
  for (; !done; ) yield;
}
