try {
  f();
} catch (e) {
  throw new Error("x", { cause: e });
}
try {
  f();
} catch (e) {
  throw e;
}
try {
  f();
} catch (e) {
  throw new AggregateError([e], "m", { cause: e });
}
try {
  run();
} catch (error) {
  handlers = {
    retry() {
      throw new Error("retry is not possible");
    },
    get last() {
      throw new Error("nothing ran");
    },
  };
}
