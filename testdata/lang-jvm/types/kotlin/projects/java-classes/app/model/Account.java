package app.model;

public class Account {
  private final String name;
  public long balance;

  public Account(String name, long balance) {
    this.name = name;
    this.balance = balance;
  }

  public String getName() {
    return name;
  }

  public boolean isActive() {
    return balance > 0;
  }

  public void deposit(long amount) {
    balance += amount;
  }
}
