try {
  load();
} catch (error) {
  throw error;
}
try {
  run();
} catch (error) {
  retry();
}
