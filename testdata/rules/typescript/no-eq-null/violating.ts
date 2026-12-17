const value = Math.random() > 0.5 ? 1 : null;
if (value == null) {
  console.info('none');
}
if (null != value) {
  console.info('some');
}
