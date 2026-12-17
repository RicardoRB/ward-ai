const limit = 10;

export function sum(values) {
  let result = 0;
  for (const value of values) {
    result += value;
  }
  return result > limit ? limit : result;
}

export function pair(first) {
  return (second) => first + second;
}

// const limit = 20; inside a comment is not a declaration
export const text = 'const limit = 20;';
