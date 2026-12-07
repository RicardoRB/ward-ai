// @flow
function isList(v: mixed): v is $ReadOnlyArray<mixed> { return Array.isArray(v); }
const isText = (v: mixed): v is string => typeof v === 'string';
function check(v: mixed): implies v is number { return typeof v === 'number'; }
class Guard {
  test(v: mixed): v is Date { return v instanceof Date; }
}
