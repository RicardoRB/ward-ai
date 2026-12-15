// the setter of __proto__ runs on Object.assign but not on spread
const body = JSON.parse('{ "__proto__": { "a": 42 } }');
const copy = Object.assign({}, body);
