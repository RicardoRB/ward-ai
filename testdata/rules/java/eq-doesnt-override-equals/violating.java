class Sub extends Base {
  int extra;
}

class Base {
  public boolean equals(Object o) { return true; }
  public int hashCode() { return 0; }
}

class Ticket {
  public boolean equals(Object o) { return this == o || o instanceof Ticket; }
}

class SeatTicket extends Ticket {
  int seat;
}

abstract class Roster extends Ticket implements java.util.Collection<String> {
  int season;
}

abstract class Span {
  abstract int start();

  public boolean equals(Object o) { return o instanceof Span && ((Span) o).start() == start(); }
}

class Booking extends Span {
  private final int begin;
  private final int room;

  Booking(int begin, int room) {
    this.begin = begin;
    this.room = room;
  }

  int start() {
    return begin;
  }
}

class Offset extends Span {
  private int base;

  int start() {
    return base + 1;
  }
}
