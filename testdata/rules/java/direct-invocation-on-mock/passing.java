import org.mockito.Mockito;

class Sample {
  interface Account { void checkBalance(); }

  void test() {
    Account account = Mockito.mock(Account.class);
    Mockito.verify(account).checkBalance();
    run(account);
  }

  void run(Account account) {}
}
