
function find(items, wanted) {
  for (const item of items) {
    if (item === wanted) {
      return item;
    }
  }
  for (const item of items) {
    if (!item) {
      continue;
    }
    return item;
  }
  for (const item of items) {
    const read = () => {
      return item;
    };
    read();
  }
  // for (const x of y) { break; }
  const text = 'while (a) { return; }';
  return text;
}
