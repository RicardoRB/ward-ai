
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
function report(flag: boolean): void {
  if (flag) {
    return log(flag);
  }
  return;
}
async function send(flag: boolean): Promise<void> {
  if (flag) {
    return;
  }
  return log(flag);
}
class Writer {
  write(done: boolean): void | never {
    if (done) {
      return close();
    }
    return;
  }
}
const stopAll = (flag: boolean): void => {
  if (flag) {
    return stop(flag);
  }
  return;
};
async function either(flag: boolean): Promise<void | number> {
  if (flag) {
    return 42;
  }
  return;
}
function grouped(flag: boolean): (void) | number {
  if (flag) {
    return 1;
  }
  return;
}
