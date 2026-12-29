package app.config;

import static app.config.Defaults.BufferSize;
import static app.config.Defaults.Codec;
import static app.config.Defaults.Open;
import static app.config.Defaults.Mode.Fast;
import static app.config.Derived.Node;
import static app.config.Limits.MaxDepth;
import static org.example.Unknown.Widget;
import static java.util.Map.*;

class Defaults {
  static final int BufferSize = 4096;
  static final Object Codec = new Object();

  static class Codec {}

  static class Open {}

  static void Open() {}

  enum Mode {
    Fast,
    Slow
  }
}

interface Limits {
  int MaxDepth = 8;
}

class Base {
  static class Node {}
}

class Derived extends Base {}
