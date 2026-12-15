'use strict'

var search = document.querySelector('[type=search]');
search.addEventListener('keyup', function () {
  return search.value;
});

import('./named-exports.mjs').catch((err) => {
  process.nextTick(() => {
    throw err;
  });
});
