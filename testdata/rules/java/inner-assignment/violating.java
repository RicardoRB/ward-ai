class Violating {
  void run(int input) {
    int first;
    int second;
    first = second = input;
    if ((first = input) > 1) {
      second = 2;
    }
    int third = first = 3;
  }
}
