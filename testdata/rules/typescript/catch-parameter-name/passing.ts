try {
  run();
} catch (err) {
  throw err;
}

try {
  run();
} catch (_) {
  throw new Error('failed');
}
