interface Box {
  get value(): string;
  set value(newValue: number);
}
class Counter {
  get count(): number {
    return 1;
  }
  set count(next: string) {}
}
