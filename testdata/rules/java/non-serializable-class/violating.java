class Sample implements java.io.Serializable {
  Helper helper;
  transient Helper skipped;
  static Helper shared;
  int count;
}

class Helper {
}

class Concrete implements java.io.Serializable {
  Leaf leaf;
}

class Leaf extends Helper {
}
