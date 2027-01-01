export function label(x) {
  switch (x) {
    case 1:
      return 'one';
    default:
      return 'other';
  }
}

export function measure(value) {
  switch (typeof value) {
    case 'string':
    case 'number':
    case 'bigint':
    case 'boolean':
      return 1;
    case 'symbol':
    case 'undefined':
      return 0;
    case 'object':
    case 'function':
      return 2;
  }
}

export function sign(amount) {
  const kind = amount > 0 ? 'gain' : 'loss';
  switch (kind) {
    case 'gain':
      return '+';
    case 'loss':
      return '-';
  }
}

export function ready(count) {
  switch (count > 0) {
    case true:
      return 'yes';
    case false:
      return 'no';
  }
}
