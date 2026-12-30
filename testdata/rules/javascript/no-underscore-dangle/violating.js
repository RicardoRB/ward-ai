const _hidden = 1;
const trailing_ = 2;
const o = { _inner: 3 };
console.info(o._inner, _hidden, trailing_);
const { size } = measure({ _inner: 1 });
const [left] = [_hidden], _right = size;
