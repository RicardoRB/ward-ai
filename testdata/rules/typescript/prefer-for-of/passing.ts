function show(items: string[], other: string[]): void {
  for (let i = 0; i < items.length; i++) {
    console.log(i, items[i]);
  }
  for (let i = 0; i < items.length; i++) {
    items[i] = items[i].trim();
  }
  for (let i = 0; i < items.length; i++) {
    console.log(other[i]);
  }
  for (let i = 1; i < items.length; i++) {
    console.log(items[i]);
  }
  for (let i = 0; i < items.length; i += 2) {
    console.log(items[i]);
  }
  for (let i = 0; i < items.length; i++) {
    delete items[i];
  }
  for (let i = 0; i < items.length; i++) {
    console.log("items[i]", 'items[i]');
  }
  // for (let i = 0; i < items.length; i++) { console.log(items[i]); }
  for (const item of items) {
    console.log(item);
  }
}
