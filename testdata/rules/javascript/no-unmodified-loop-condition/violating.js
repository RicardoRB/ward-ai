export function wait(limit) {
  let count = 0;
  while (count < limit) {
    console.log('waiting');
  }
}

export function poll(ready) {
  do {
    console.log('polling');
  } while (!ready);
}
export function* generate(done) {
  while (!done) {
    yield 1;
  }
  do yield* more(); while (!done);
  for (; !done; ) yield;
}
