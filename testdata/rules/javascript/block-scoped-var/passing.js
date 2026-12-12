export function pick(flag) {
  var chosen = 0;
  if (flag) {
    chosen = 1;
  }
  return chosen;
}

export function inner(flag) {
  if (flag) {
    var local = 2;
    return local;
  }
  return 0;
}

// if (flag) { var chosen = 1; } return chosen; in a comment
export const text = 'if (flag) { var chosen = 1; } return chosen;';
