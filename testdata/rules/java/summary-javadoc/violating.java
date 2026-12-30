class Violating {
  /**
   * Missing the period
   */
  void run() {
  }

  /**
   * @return nothing
   */
  int value() {
    return 1;
  }
}

class Unfinished {
  /** {@summary No period here} */
  int tagged;

  /** Matches java.util.* */
  int wildcard;

  /** Returns the count<br> */
  int broken;
}

class Globs {
  /** *.* and others */
  int glob;

  /** The <b>value.</b>s */
  int bold;
}
