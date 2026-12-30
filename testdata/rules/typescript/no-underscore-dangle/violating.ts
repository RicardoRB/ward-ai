const _hidden = 1;
const trailing_ = 2;
const o = { _inner: 3 };
console.info(o._inner, _hidden, trailing_);
function readLocal(input: string): string {
  const _copy = input;
  return _copy;
}
function readMember(_input: { _secret: string }): string {
  return _input._secret;
}
const { size } = measure({ _inner: 1 });
const [left] = [_hidden], _right = size;
