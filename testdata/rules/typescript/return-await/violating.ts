declare function fetchValue(): Promise<number>;
async function guarded() {
  try {
    return fetchValue();
  } catch (error) {
    return 0;
  }
}
async function plain() {
  return await fetchValue();
}
