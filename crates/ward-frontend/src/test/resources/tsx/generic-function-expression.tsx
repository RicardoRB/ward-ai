export const f = function <T>(a: T) {
  return <div />;
};
export const g = async function* <T>(a: T) {
  yield <span>{String(a)}</span>;
};
