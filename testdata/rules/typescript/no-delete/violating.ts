function clear(entry) {
  delete entry;
}
delete registry["main"];
delete process.env;
function drop(users: string[], id: number) {
  delete users[id];
}
function clear(process) {
  delete process.env.X;
}
