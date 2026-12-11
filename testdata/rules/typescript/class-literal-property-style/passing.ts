
class Config {
  readonly name = 'config';
  get size() {
    return this.items.length;
  }
  get label() {
    return `item ${this.id}`;
  }
  get value() {
    this.touch();
    return 1;
  }
}
// get a() { return 1; }
const text = 'get a() { return 1; }';
