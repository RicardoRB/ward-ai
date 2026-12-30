const _hidden = 1;
const trailing_ = 2;
const o = { _inner: 3 };
console.info(o._inner, _hidden, trailing_);
const [_first] = readPair();
const { stored: _stored, ..._others } = readRecord();
function fill({ run = () => { const _inner = 1; return _inner; } }) { return run; }
