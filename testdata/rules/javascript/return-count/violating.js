export function grade(score) {
  if (score > 90) {
    return 'a';
  }
  if (score > 80) {
    return 'b';
  }
  return 'c';
}

export const classify = (score) => {
  const inner = () => {
    return 1;
  };
  if (score > 1) return inner();
  if (score > 0) return 2;
  return 3;
};
