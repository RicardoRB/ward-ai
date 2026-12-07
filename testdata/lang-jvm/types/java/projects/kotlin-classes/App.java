package app;

import app.model.Account;
import app.model.Status;
import java.util.List;

public class App extends Base {
  private final Repository repo;

  App(Repository repo) {
    this.repo = repo;
  }

  String describe(Account account) {
    String name = account.getName();
    int balance = account.getBalance();
    Status status = Status.OPEN;
    Account found = repo.find(name);
    List<Account> all = repo.all();
    int size = all.size();
    Account created = new Account("n", 1);
    Dup dup = new Dup();
    String chosen = dup.fromJava();
    Shared shared = new Shared();
    int count = shared.count();
    return name + balance + status + found + size + created + chosen + count + limit() + repo.label();
  }
}
