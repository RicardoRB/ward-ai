
class Formatter {
  constructor(private readonly scale: number) {}
  static create(): Formatter {
    return new Formatter(2);
  }
  apply(items: number[]): number[] {
    return items.map((item) => item * this.scale);
  }
  override toString(): string {
    return 'fixed';
  }
  abstract total(): number;
  get size(): number {
    return this.scale;
  }
  declare check: string;
}
// class A { m() { return 1; } }
const text = 'class A { m() { return 1; } }';

abstract class Handler {
  abstract name(): string;
}
class Concrete extends Handler {
  name(): string {
    return 'concrete';
  }
}
interface Named {
  name(): string;
}
class Plain implements Named {
  name(): string {
    return 'plain';
  }
}
let Loader: typeof Base;
Loader = class Loader extends Base {
  fetch(url: string) {
    return url;
  }
};
const Sub = class extends (Base as any) {
  parse() {
    return 'PARSE';
  }
} as any;
class Box {
  toJSON() {
    return { box: true };
  }
}
class Health {
  @Get()
  check(): string {
    return 'ok';
  }
}
