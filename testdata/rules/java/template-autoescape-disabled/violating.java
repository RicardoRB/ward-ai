import io.pebbletemplates.pebble.PebbleEngine;

class Engines {
  Object pebble() {
    return new PebbleEngine.Builder().autoEscaping(false).build();
  }

  void other(Object engine) {
    engine.setAutoEscape(false);
  }
}
