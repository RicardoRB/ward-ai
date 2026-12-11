const value = Math.random() > 0.5 ? 1 : null;
if (value === null) {
  console.info('none');
}
if (value !== null && value !== undefined) {
  console.info('some');
}
if (value == 0) {
  console.info('zero');
}
