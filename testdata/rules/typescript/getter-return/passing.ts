class C {
  get c(): number {
    return 1;
  }
  set c(v: number) {
    void v;
  }
}
export type Shape = {
  get side(): number;
  set side(value: number);
};
export declare class Ambient {
  get side(): number;
}
function assertNever(value: never): never {
  throw new Error(String(value));
}
const failWith = (message: string): never => {
  throw new Error(message);
};
export class Kinds {
  kind: "a" | "b" = "a";
  get size(): number {
    switch (this.kind) {
      case "a":
        return 1;
      case "b":
        return 2;
      default:
        assertNever(this.kind);
    }
  }
  get weight(): number {
    if (this.kind === "a") {
      return 1;
    }
    failWith("unknown kind");
  }
}

const forever = { get next() { while (true) { if (read()) { return 1; } } } };
