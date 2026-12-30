export function label(x) {
  switch (x) {
    case 1:
      return 'one';
  }
  return 'other';
}

export function describe(value) {
  switch (typeof value) {
    case 'object':
      return 'o';
    case 'function':
      return 'f';
  }
}

export function sign(amount) {
  const kind = amount > 0 ? 'gain' : amount < 0 ? 'loss' : 'none';
  switch (kind) {
    case 'gain':
      return '+';
    case 'loss':
      return '-';
  }
}

export function grade(score) {
  switch (true) {
    case score > 90:
      return 'high';
  }
  return 'low';
}

export function ready(count) {
  switch (count > 0) {
    case true:
      return 'yes';
  }
  return 'no';
}
