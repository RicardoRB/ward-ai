function skip(items: string[]): void {
  for (let i = 0; i < items.length; i++) {
    if (items[i] === "") {
      i++;
    }
    i += 2;
  }
  for (var j = 10; j > 0; j--) {
    --j;
    j = j - 1;
  }
}
