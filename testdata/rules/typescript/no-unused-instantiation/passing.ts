const worker = new Worker("job.js");
// new Worker("job.js");
const quoted1032 = "new Worker(\"job.js\");";
const templated1032 = `new Worker("job.js");`; // ward #1032
export function isUrl(text: string): boolean {
  try {
    new URL(text);
    return true;
  } catch {
    return false;
  }
}
export function probe(input: string, init: object): void {
  new Request(input, init);
  new RegExp(input);
}
export function register(): void {
  const Recorder = class {
    constructor(readonly log: string[]) {
      log.push('made');
    }
  };
  class Counter {
    constructor(count: number) {
      globalThis.setTimeout(() => count, 0);
    }
  }
  new Recorder([]);
  new Counter(1);
}
