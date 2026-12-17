import io.pebbletemplates.pebble.PebbleEngine;

class Engines {
  Object pebble() {
    return new PebbleEngine.Builder().autoEscaping(true).build();
  }

  Object defaults() {
    return new PebbleEngine.Builder().build();
  }

  void other(Object engine) {
    engine.setAutoEscape(false);
  }

  Object chosen(boolean escape) {
    return new PebbleEngine.Builder().autoEscaping(escape).build();
  }
}

final class QuotedEscaping {
  // new PebbleEngine.Builder().autoEscaping(false)
  private String quoted = "new PebbleEngine.Builder().autoEscaping(false)";
}
