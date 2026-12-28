const saved = Array.prototype.includes;
Array.prototype.contains = saved;
String.prototype.includes = saved;

let replaced = Array.prototype.push;
replaced = () => 0;
Array.prototype.push = replaced;

function install(original) {
  Array.prototype.map = original;
}

const bound = Array.prototype.filter.bind([]);
Array.prototype.filter = bound;
