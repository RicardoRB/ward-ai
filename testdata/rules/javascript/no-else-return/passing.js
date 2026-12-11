export function sign(value) {
  if (value < 0) {
    return 'negative';
  }
  return 'other';
}
export function pick(parts, strict) {
  let token;
  if (strict) {
    throw new Error('strict');
  } else {
    token = parts[0];
  }
  return token;

export function check(value) {
  if (value < 0) {
    throw new RangeError('negative');
  } else {
    return value;
  }
}

export function pick(value) {
  if (value < 0) {
    throw new RangeError('negative');
  } else if (value > 9) {
    throw new RangeError('large');
  } else {
    throw new RangeError('other');
  }
}
