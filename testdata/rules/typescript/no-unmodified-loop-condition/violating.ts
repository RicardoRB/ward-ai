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
