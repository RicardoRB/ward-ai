interface Box {
  get value(): string;
  set value(newValue: string);
}
class Counter {
  get count(): number {
    return 1;
  }
  set count(next: number) {}
  get label() {
    return "";
  }
  set label(next: string) {}
  get other(): string {
    return "";
  }
  set other(next: string | number) {}
}
