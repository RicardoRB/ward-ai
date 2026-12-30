const visible = 1;
const snake_case = 2;
const o = { inner: 3 };
console.info(o.inner, visible, snake_case, __dirname, __filename);
const _ = require('lodash');
console.info(_.map([]));
const handler = (_request, response) => response.end();
function onEvent(_event, payload) {
  return payload;
}
function toPath(_path) {
  return _path.map((seg) => seg.trim());
}
const single = _only => _only + 1;

// A plain read of a name declared elsewhere is not a declaration or a member name.
function readOnly(count) {
  return _hidden + count;
}
const [_first, ..._rest] = readPair();
const { _id, stored: _stored, ..._others } = readRecord();
const { nested: { _deep } } = readRecord();
for (const { _key } of readRecords()) {
  console.info(_key);
}
export const passedOn = [_first, _rest, _id, _stored, _others, _deep];
