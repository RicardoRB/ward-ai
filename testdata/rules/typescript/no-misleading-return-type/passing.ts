function status(ready: boolean): "ready" | "waiting" {
  return ready ? "ready" : "waiting";
}
function same(): string {
  return "one";
}
function mixed(flag: boolean, text: string): string {
  if (flag) {
    return "fixed";
  }
  return text;
}
class Greeter {
  greet(flag: boolean): string {
    if (flag) return "hello";
    return "hi";
  }
}
function none(): void {
  return;
}
