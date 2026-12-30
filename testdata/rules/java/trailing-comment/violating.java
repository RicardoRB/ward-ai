class Sample {
  int count = 1; // the count

  void run() {
    count++; /* bump */
  }
}

class Ends {
  void run() {
    stop(); /* first */ /* second */
  }
}

class Closers {
  void run() {
    stop(); /* done */ }
}

class Filled {
  void run() {
    while (next()) { stop(); /* spin */ }
  }
}
