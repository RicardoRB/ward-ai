final class Check {
  boolean test(Token token, Task task) {
    return token.equals(task);
  }
}

final class Token {}
interface Task {}
