let helper = require("./helper");

var counter = 0;

function bump() {
  var local = helper(counter);
  return local;
}

// var counter = 0;
const quoted1032 = "var counter = 0;";
const templated1032 = `function bump() {}`; // ward #1032

module.exports = { bump };
