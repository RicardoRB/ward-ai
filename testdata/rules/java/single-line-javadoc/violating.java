class Violating {
  /** @return the value */
  int value() {
    return 1;
  }
}

class Markup {
  /** <p>@return the value */
  int paragraph;

  /** The value.<br> @return it */
  int broken;

  /** {@code x} @return it */
  int coded;
}
