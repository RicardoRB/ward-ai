/**
 * @flow
 * @enableX
 */
function f(x: Array<{a: [number, string]}>) {}
function g(x: Map<string, {a: [number, string], b: $ReadOnly<{c: [1]}>}>): void {}
