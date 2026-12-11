
function pick(flag) {
  if (flag) {
    return 1;
  }
  return 2;
}
function stop(flag) {
  if (flag) {
    return;
  }
  log(flag);
}
function outer() {
  const inner = () => {
    return 1;
  };
  inner();
  return;
}
function fallOff(flag) {
  if (flag) {
    return 1;
  }
}
// function a() { if (x) { return 1; } return; }
const text = 'function a() { if (x) { return 1; } return; }';
