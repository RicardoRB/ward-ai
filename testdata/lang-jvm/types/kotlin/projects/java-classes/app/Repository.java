package app;

import app.model.Account;
import java.util.List;

public interface Repository {
  Account find(String id);

  int count();

  List<Account> all();

  static String label(int count) {
    return "n=" + count;
  }
}
