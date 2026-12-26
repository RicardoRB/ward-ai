class Sample {
  boolean same(String left, String right) {
    return left.equals(right);
  }

  boolean kind(Color a, Color b) {
    return a == b;
  }

  @Override
  public boolean equals(final Object other) {
    return this == other;
  }

  boolean console(java.io.InputStream in) {
    return in == System.in;
  }

  boolean ownerThread(Thread owner) {
    return Thread.currentThread() == owner;
  }

  boolean sameThread(Thread first, Thread second) {
    return first != second;
  }

  int order(Parcel first, Parcel second) {
    if (first == second) {
      return 0;
    }
    return first.compareTo(second);
  }

  boolean alike(Parcel first, Parcel second) {
    return (first == second) || (first != null && first.equals(second));
  }

  boolean unlike(Parcel first, Parcel second) {
    return first != second && !java.util.Objects.equals(first, second);
  }

  boolean fieldsAlike(Parcel first, Parcel second) {
    if (first == second) return true;
    if (first == null || second == null) return false;
    int size = first.size;
    return size == second.size;
  }

  boolean namesAlike(Parcel first, Parcel second) {
    if (first == second) return true;
    String left = first.toString();
    Object right = (Object) second;
    return left.equals(right.toString());
  }

  boolean built(Parcel first, Parcel second) {
    if (first == second) return true;
    return new Matcher().add(first, second).matches();
  }

  Sample append(Parcel[] first, Parcel[] second) {
    if (first == second) return this;
    return append((Object[]) first, (Object[]) second);
  }

  Sample append(Object[] first, Object[] second) {
    return this;
  }

  Boolean parsed(String text) {
    if (text == YES) return Boolean.TRUE;
    if (text == null) return null;
    switch (text.length()) {
      case 2:
        return Boolean.FALSE;
      default:
        return null;
    }
  }

  boolean self(Parcel parcel) {
    return this == parcel.owner || parcel.owner != Sample.this;
  }

  boolean sentinel(Parcel parcel) {
    return parcel == NONE || parcel == Sample.NONE || parcel == Parcel.EMPTY || Boolean.TRUE == parcel.flag;
  }

  boolean markerCode(String code) {
    return code == UNSET;
  }

  boolean unchanged(Parcel parcel) {
    Parcel rewritten = parcel.size > 0 ? rewrite(parcel) : parcel;
    return rewritten == parcel;
  }

  boolean unchangedElement(Parcel[] parcels) {
    Parcel rewritten = rewrite(parcels[0]);
    return rewritten != parcels[0];
  }

  boolean identityType(Token first, Token second, Runnable task, Runnable other) {
    return first == second || task == other && first != other.getClass().cast(task);
  }

  boolean unknownLibrary(com.example.Missing first, com.example.Missing second, Derived third) {
    return first == second || third == third.next;
  }

  <T> boolean typeVariable(T first, T second) {
    return first == second;
  }

  boolean oneMissing(Parcel first, Parcel second) {
    if (first == null || second == null) return first == second;
    return first.equals(second);
  }

  boolean oneMissingChoice(Parcel first, Parcel second) {
    return first == null || second == null ? first == second : first.equals(second);
  }

  Object lambdaProxy() {
    java.lang.reflect.InvocationHandler handler = (proxy, method, args) -> proxy == args[0];
    return handler;
  }

  Object anonymousProxy() {
    return new java.lang.reflect.InvocationHandler() {
      @Override
      public Object invoke(Object proxy, java.lang.reflect.Method method, Object[] args) {
        return proxy == args[0];
      }
    };
  }

  private static final Parcel NONE = new Parcel();
  private static final String UNSET = new String("");
  private static final String YES = "yes";

  Parcel rewrite(Parcel parcel) {
    return parcel;
  }
}

enum Color {
  RED,
  GREEN
}

class Parcel implements Comparable<Parcel> {
  static final Parcel EMPTY = new Parcel();
  int size;
  Object owner;
  Boolean flag;

  @Override
  public boolean equals(Object other) {
    return other instanceof Parcel parcel && parcel.size == size;
  }

  @Override
  public int hashCode() {
    return size;
  }

  Parcel[] rewritten() {
    return new Parcel[0];
  }

  @Override
  public int compareTo(Parcel other) {
    return Integer.compare(size, other.size);
  }
}

class Token {
  @Override
  public boolean equals(Object other) {
    return this == other;
  }

  @Override
  public int hashCode() {
    return 1;
  }
}

class Derived extends com.example.Base {
  Derived next;
}

class Proxies implements java.lang.reflect.InvocationHandler {
  @Override
  public Object invoke(Object proxy, java.lang.reflect.Method method, Object[] args) {
    return proxy == args[0];
  }
}

class Matcher {
  Matcher add(Parcel first, Parcel second) {
    return this;
  }

  boolean matches() {
    return true;
  }
}

class Scanner implements Marks {
  boolean done(Parcel parcel) {
    return parcel == END || parcel == Marks.END;
  }

  boolean kept(Parcel parcel) {
    for (Parcel next : parcel.rewritten()) {
      if (next == parcel) return true;
    }
    return false;
  }
}

interface Marks {
  Parcel END = new Parcel();
}

class Tickets {
  private static final java.math.BigInteger MARK = new java.math.BigInteger("1");
  private final Object lock = new Object();
  private Object issued;

  boolean held(Object given) {
    return given == lock || this.lock != given;
  }

  boolean issue() {
    Object token = new Object();
    this.issued = token;
    return this.issued == token;
  }

  boolean inferred(Object given) {
    var mark = new Object();
    return given != mark;
  }

  boolean plain(Object given) {
    Object token = new Token();
    return given == token;
  }

  boolean marked(java.math.BigInteger value) {
    return value == MARK;
  }
}
