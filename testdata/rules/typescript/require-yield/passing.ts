function* gen() {
  yield 1;
}
async function* frames(a: boolean) {
  if (a) {
    yield* one();
  } else {
    yield* two();
  }
}
function* delegating() {
  yield* inner();
}
function* nested(items: number[]) {
  for (const item of items) {
    if (item > 0) {
      try {
        yield* inner();
      } finally {
        cleanup();
      }
    }
  }
}
const expression = function* () {
  yield* inner();
};
const arrowHolder = {
  *method() {
    yield* inner();
  },
};
class Source {
  *items() {
    yield* inner();
  }
}
