const worker = new Worker("job.js");
// new Worker("job.js");
const quoted1032 = "new Worker(\"job.js\");";
const templated1032 = `new Worker("job.js");`; // ward #1032
export function isUrl(text) {
  try {
    new URL(text);
    return true;
  } catch {
    return false;
  }
}
export function probe(input, init) {
  new Request(input, init);
}
export function register() {
  class Counter {
    constructor(count) {
      globalThis.setTimeout(() => count, 0);
    }
  }
  new Counter(1);
}
