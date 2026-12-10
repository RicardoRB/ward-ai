class C {
  get c(): number {
    console.log(1);
    return 1;
  }
  get d(): number {
    console.log(2);
  }
  get e(): number {
    return;
  }
  get f(): number {
    if (c) {
      return 1;
    }
    return 2;
  }
}
function noteOnly(value: string): void {
  console.log(value);
}
function logOnly(value: string) {
  console.log(value);
}
class Quiet {
  get size(): number {
    noteOnly("size");
  }
  get weight(): number {
    logOnly("weight");
  }
}
