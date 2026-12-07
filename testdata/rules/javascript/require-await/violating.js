async function a() {
  return 1;
}
const b = async () => {
  console.log(1);
};
async function c() {
  await a();
}
const g = async () => 1;
async function h() {
  const noop = async () => {};
  return noop;
}
const p = async () => ({});
