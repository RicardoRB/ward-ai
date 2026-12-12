function count(items: string[]): number {
  let total = 0;
  for (let i = 0; i < items.length; i++) {
    total += i;
    const next = i + 1;
    console.log(next, "i++", 'i = 1');
    // i++;
  }
  for (const item of items) {
    total += item.length;
  }
  let index = 0;
  for (let i = 0; i < 3; i++) {
    index++;
  }
  return total;
}
