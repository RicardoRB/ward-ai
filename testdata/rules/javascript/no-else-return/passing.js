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
}
