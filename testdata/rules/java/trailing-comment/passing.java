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

class Named {
  void run(boolean ready) {
    send(/* name */ null, 1);
    if (/* either */ ready) {
    }
    int size = /* bytes */ 4;
    Object o = /* two
        lines */ null;
  }
}

class Empty {
  void run(boolean ready) {
    each(t -> { /* NOP */ });
    while (next()) { /* spin */ }
  }
}
