function* gen() {
  yield 1;
}
function* noop() {}
const empty = function* () {};
async function* frames(a) {
  if (a) {
    yield* one();
  } else {
    yield* two();
  }
}
function* delegating() {
  yield* inner();
}
function* nested(items) {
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
const holder = {
  *method() {
    yield* inner();
  },
};
class Source {
  *items() {
    yield* inner();
  }
}
