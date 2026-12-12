export function tally(items) {
  let sum = 0;
  {
    for (const item of items) {
      sum += item;
    }
  }
  return sum;
}

{
  console.log('loaded');
}
