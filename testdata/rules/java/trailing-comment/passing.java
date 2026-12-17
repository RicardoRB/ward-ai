class Sample {
  // before
  int count = 1;

  void run() {
    if (count > 0) {
    } // end of if
    foo(
        count
    ); // closer
    /* own line */
    String text = "x // not a comment";
  }
}
