// passes
final class Check {
  boolean test(Token token, Task task) {
    return token.equals(task);
  }
}

final class Token implements Task {}
interface Task {}
