
class Formatter {
  constructor() {
    this.scale = 2;
  }
  static create() {
    return new Formatter();
  }
  apply(items) {
    return items.map((item) => item * this.scale);
  }
  get size() {
    return this.scale;
  }
  describe() {
    return super.toString();
  }
  #field = () => 1;
  #abstractLike;
}
// class A { m() { return 1; } }
const text = 'class A { m() { return 1; } }';

class Pool {
  #size = 0

  /** Shared instance. */
  static get shared() {
    return 1;
  }

  /** Builds one. */
  static make() {
    return new Pool();
  }
}
class Box {
  toJSON() {
    return { box: true };
  }
}
const Sub = class extends Base {
  parse() {
    return 'PARSE';
  }
};
