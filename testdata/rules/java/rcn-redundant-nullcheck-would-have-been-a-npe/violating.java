final class Check {
  int test(Object value) {
    int hash = value.hashCode();
    if (value == null) {
      return 0;
    }
    return hash;
  }
}

final class Fetch {
  interface Reply extends java.io.Closeable {
    boolean ok();
  }

  boolean load(Reply reply) throws java.io.IOException {
    boolean ready = reply.ok();
    try {
      return ready;
    } finally {
      if (reply != null) {
        reply.close();
      }
    }
  }
}
