export function grade(score: number) {
  if (score > 90) {
    return 'a';
  }
  if (score > 80) {
    return 'b';
  }
  return 'c';
}

export const classify = (score: number) => {
  const inner = () => {
    return 1;
  };
  if (score > 1) return inner();
  if (score > 0) return 2;
  return 3;
};
