package demo;

final class Chars {
  // (char) -1 wraps around
  static final String TEXT = "(char) -1";

  char a = (char) 65;
  int b = (int) -1;
  char c = Character.MAX_VALUE;

  char next(char value) {
    return (char) (value - 1);
  }
}
