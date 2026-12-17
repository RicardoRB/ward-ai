function check(value) {
  if (value !== null && value instanceof Date) {
    return true;
  }
  return value != undefined && value instanceof Map;
}
