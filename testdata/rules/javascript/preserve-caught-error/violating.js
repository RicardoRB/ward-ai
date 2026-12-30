try {
  f();
} catch (e) {
  throw new Error("x");
}
try {
  f();
} catch ({ m }) {
  throw new Error("y");
}
try {
  f();
} catch (e) {
  throw new TypeError("z", { cause: 1 });
}
try {
  run();
} catch (error) {
  handlers = { code: fail(() => 1) };
  if (handlers) {
    throw new Error("run failed");
  }
}
