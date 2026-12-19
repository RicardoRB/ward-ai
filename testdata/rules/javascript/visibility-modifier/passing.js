class Account {
  #owner = "";
  static #limit = 10;
  #text = "balance = 0";
  // balance = 0;
  total() {
    return this.#owner.length;
  }
  get size() {
    return this.#text.length;
  }
}
