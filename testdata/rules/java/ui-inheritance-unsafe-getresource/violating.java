class Sample {
  Object load() {
    Object resource = getClass().getResource("a.txt");
    return resource;
  }
}

interface Loader {
  default Object open() {
    return getClass().getResourceAsStream("b.txt");
  }
}
