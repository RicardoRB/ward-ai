async function c() {
  await a();
}
async function d() {
  await c();
  const f = () => {
    return 1;
  };
  return f();
}
const noop = async () => {};
async function empty() {}
const anonymous = async function () {};
const o = { async m() {} };
