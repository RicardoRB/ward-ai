
function first(items) {
  for (const item of items) {
    return item;
  }
  return null;
}
function once(list) {
  while (list.length > 0) {
    list.pop();
    break;
  }
  for (let i = 0; i < 3; i += 1) throw new Error('stop');
}
