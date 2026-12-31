class Passing {
  /** Does it. */
  void run() {
  }

  /**
   * Returns the value.
   *
   * @return the value
   */
  int value() {
    return 1;
  }

  /** {@inheritDoc} */
  void other() {
  }
}

class Markup {
  /**
   * {@summary A summary with its own period.}
   */
  int tagged;

  /** Returns the count.<br> */
  int broken;

  /** <p>Returns the size.</p> */
  int wrapped;

  /**
   * Reads {@code
   * @Marker} from the source.
   */
  int literal;
}
