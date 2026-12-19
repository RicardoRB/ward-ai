










declare function fetchValue(): Promise<number>;
async function guarded() {
  try {
    return await fetchValue();
  } catch (error) {
    return 0;
  }
}
async function plain() {
  return fetchValue();
}
function sync() {
  try {
    return fetchValue();
  } catch (error) {
    return fetchValue();
  }
}
