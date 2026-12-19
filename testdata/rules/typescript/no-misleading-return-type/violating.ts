function status(ready: boolean): string {
  if (ready) {
    return "ready";
  }
  return "waiting";
}
function pick(flag: boolean): number {
  if (flag) return 1;
  return 2;
}
