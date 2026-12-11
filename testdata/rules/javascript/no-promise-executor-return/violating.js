
const sleep = new Promise((resolve) => setTimeout(resolve, 10));
const pending = new Promise(function (resolve) {
  return resolve(1);
});
const later = new Promise((resolve) => {
  if (ready) {
    return resolve(2);
  }
  start(resolve);
});
