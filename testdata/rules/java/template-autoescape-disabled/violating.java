import io.pebbletemplates.pebble.PebbleEngine;

class Engines {
  Object pebble() {
    return new PebbleEngine.Builder().autoEscaping(false).build();
  }

  Object second() {
    return new PebbleEngine.Builder().strictVariables(true).autoEscaping(false).build();
  }
}
