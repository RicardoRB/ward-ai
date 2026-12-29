import { afterEach, beforeEach, it } from 'vitest';

const originalIncludes = Array.prototype.includes;
const { toJSON, toString: originalText } = Date.prototype;

it('restores in a finally block', () => {
  try {
    run();
  } finally {
    Array.prototype.includes = originalIncludes;
  }
});

let originalTrim;
beforeEach(() => {
  originalTrim = String.prototype.trim;
});
afterEach(() => {
  String.prototype.trim = originalTrim;
  Date.prototype.toJSON = toJSON;
  Date.prototype.toString = originalText;
});

const originalFlat = (Array.prototype as any).flat;
(Array.prototype as any).flat = originalFlat;
Array.prototype.includes = originalIncludes!;
