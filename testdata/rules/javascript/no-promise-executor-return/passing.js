
const sleep = new Promise((resolve) => {
  setTimeout(resolve, 10);
});
const early = new Promise((resolve) => {
  if (ready) {
    resolve(1);
    return;
  }
  start(resolve);
});
const inner = new Promise((resolve) => {
  const helper = () => {
    return 3;
  };
  resolve(helper());
});
const other = new Other((resolve) => resolve(4));
// new Promise((resolve) => resolve(5));
const text = 'new Promise((resolve) => resolve(6))';
