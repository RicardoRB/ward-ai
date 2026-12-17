
class Formatter {
  label() {
    return 'fixed';
  }
  get ratio() {
    return 2;
  }
  run(items) {
    return items.map(function (item) {
      return this.scale(item);
    });
  }
}
