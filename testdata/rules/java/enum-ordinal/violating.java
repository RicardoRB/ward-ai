package demo;

import java.util.concurrent.TimeUnit;

final class Positions {
  int position(TimeUnit unit) {
    return unit.ordinal();
  }
}
