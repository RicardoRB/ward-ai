class A {
  #a = 1;
  static #s = 2;
  get #g() { return this.#a; }
  n() { return A.#s + this.#g; }
}

class Counter {
  #n = 0;
  #m = 0;
  #k = 0;
  next() {
    return this.#n++;
  }
  add() {
    const total = (this.#m += 1);
    return total;
  }
  dec() {
    return --this.#k;
  }
}
