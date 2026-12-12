export function pick(flag: boolean): number {
  var chosen = 0;
  if (flag) {
    chosen = 1;
  }
  return chosen;
}

export function sum(values: number[]): number {
  var total = 0;
  for (var index = 0; index < values.length; index++) {
    var current = values[index];
    total += current + index;
  }
  return total;
}

export function inner(flag: boolean): number {
  if (flag) {
    var local = 2;
    return local;
  }
  return 0;
}

// if (flag) { var chosen = 1; } return chosen; in a comment
export const text = 'if (flag) { var chosen = 1; } return chosen;';
