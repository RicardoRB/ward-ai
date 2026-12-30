function clear(entry) {
  delete entry;
}
delete registry["main"];
delete process.env;
const users = ['a', 'b'];
function drop(id) {
  delete users[id];
}
function clear(process) {
  delete process.env.X;
}
