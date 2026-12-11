export function sign(value: number): string {
  if (value < 0) {
    return 'negative';
  }
  return 'other';
}
export function pick(parts: string[], strict: boolean): string {
  let token: string;
  if (strict) {
    throw new Error('strict');
  } else {
    token = parts[0];
  }
  return token;
}
