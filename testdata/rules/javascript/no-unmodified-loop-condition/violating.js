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
