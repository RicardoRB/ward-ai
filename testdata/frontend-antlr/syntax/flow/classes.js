// @flow
class Counter {
  count: number = 0;
  +readOnly: string;
  -writeOnly: number;
  static instances: number = 0;
  static +shared: Map<string, number>;
  handler: (event: Event) => void;
  #secret: number = 1;
  increment(by: number = 1): this {
    this.count += by;
    return this;
  }
  static create(): Counter {
    return new Counter();
  }
  get value(): number {
    return this.count;
  }
  async load(path: string): Promise<void> {}
}
class Plain {
  name = 'x';
  run() {
    return this.name;
  }
}
