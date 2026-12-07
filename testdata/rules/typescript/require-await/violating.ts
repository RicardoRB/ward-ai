const a = async () => {
  return 1;
};
async function b() {
  return 2;
}
export const g = async () => 1;
async function h() {
  const noop = async () => {};
  return noop;
}
export const p = async () => ({});
