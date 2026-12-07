// @flow
function isString(x: mixed): boolean %checks {
  return typeof x === 'string';
}
declare function isNumber(x: mixed): boolean %checks(typeof x === 'number');
const check = (x: mixed): boolean %checks => typeof x === 'number';
