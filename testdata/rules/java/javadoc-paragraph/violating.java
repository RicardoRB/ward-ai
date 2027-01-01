class Violating {
  /**
   * First paragraph.
   *
   * Second paragraph without tag.
   */
  void run() {
  }

  /**
   * First paragraph.
   * <p>Second paragraph glued.
   */
  void other() {
  }
}

class Lists {
  /**
   * Summary.
   *
   * <ul>
   *   <li>first
   *   <p>glued to the item
   * </ul>
   */
  void listed() {}
}

class AfterContainer {
  /**
   * Summary.
   *
   * <div></div>
   * <p>after a closed box
   *
   * <blockquote>quoted
   * <p>second in the quote
   * </blockquote>
   */
  void boxes() {}
}
