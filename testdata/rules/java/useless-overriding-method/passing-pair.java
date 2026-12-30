import java.util.Objects;

abstract class Token {
  @Override
  public abstract boolean equals(Object other);

  @Override
  public int hashCode() {
    return super.hashCode();
  }
}

final class Account {
  private final String number;

  Account(String number) {
    this.number = number;
  }

  @Override
  public boolean equals(Object other) {
    return other instanceof Account account && Objects.equals(number, account.number);
  }

  @Override
  public int hashCode() {
    return super.hashCode();
  }
}

final class Ticket {
  private final int seat = 1;

  @Override
  public boolean equals(Object other) {
    return super.equals(other);
  }

  @Override
  public int hashCode() {
    return Objects.hash(seat);
  }
}

final class Voucher {
  @Override
  public boolean equals(java.lang.Object other) {
    return this == other;
  }

  @Override
  public int hashCode() {
    return super.hashCode();
  }
}

final class Badge {
  @Override
  public final boolean equals(Object other) {
    return super.equals(other);
  }

  @Override
  public int hashCode() {
    return super.hashCode();
  }
}
