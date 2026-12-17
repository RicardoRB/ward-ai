function check(value: unknown, other: unknown) {
  if (value !== null && other instanceof Date) {
    return true;
  }
  if (value instanceof Date && value !== null) {
    return false;
  }
  const text = "value !== null && value instanceof Date";
  const quoted = `value !== null && value instanceof Date`;
  // value !== null && value instanceof Date
  return value instanceof Map;
}
