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
function toPath(_path: readonly string[]): string {
  const segs = _path.map((seg: string) => seg.trim());
  return segs.join('.');
}
const reader = function (_text: string, _size?: number) {
  return _text.slice(0, _size);
};
const pick = (_key) => _key.length;
const single = _only => _only + 1;
class Box {
  size(_scale: number): number {
    return _scale * 2;
  }
}
const table = { run(_task) { return _task(); } };
const [_first, ..._rest] = readPair();
const { _id, stored: _stored, ..._others } = readRecord();
const { nested: { _deep } } = readRecord();
for (const { _key } of readRecords()) {
  console.info(_key);
}
export const passedOn = [_first, _rest, _id, _stored, _others, _deep];
