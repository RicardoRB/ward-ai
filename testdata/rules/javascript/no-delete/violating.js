function clear(entry) {
  delete entry;
}
delete registry["main"];
delete process.env;
