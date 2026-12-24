function f(x) {
  if (x) {
    return 1;
  }
  return 2;
}
function hoistedNames() {
  return 1;
  var t, r;
}
function hoistedFunction() {
  return 1;
  function inner() {}
}
function afterThrow() {
  throw new Error("no");
  function helper() {}
}
function multiline(name) {
  return render(name);
  function render(who) {
    return `hello
${who}`;
  }
}
function several() {
  return a() + b;
  // why
  function a() {
    return 'one \
two';
  }
  var b;
  async function c() {
    return `c
`;
  }
  function* d() {
    yield `d
`;
  }
  async function* e() {
    /* two
       lines */
  }
}
function thrown() {
  throw new Error('no');
  /** Joins. */
  function join() {
    return `
`;
  }
}
