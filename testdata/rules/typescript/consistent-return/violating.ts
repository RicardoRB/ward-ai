
function pick(flag) {
  if (flag) {
    return 1;
  }
  return;
}
const lookup = (key) => {
  if (!key) {
    return;
  }
  return key.length;
};
class Reader {
  read(done) {
    if (done) {
      return 'end';
    }
    return;
  }
}
function measure(flag: boolean): number | undefined {
  if (flag) {
    return 1;
  }
  return;
}
function nested(flag: boolean): { a: string | void | number } | undefined {
  if (flag) {
    return { a: 1 };
  }
  return;
}
