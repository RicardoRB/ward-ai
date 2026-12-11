class Sample {
  static Sample getInstance() { return null; }
  static Sample create(int n) { return null; }
}

class Factory {
  Factory(int size) {}
  static Factory getInstance() { return new Factory(1); }
  static Factory getInstance(int size) { return new Factory(size); }
}
