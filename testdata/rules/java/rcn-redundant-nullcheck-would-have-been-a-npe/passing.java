// passes
final class Check {
  int test(Object value) {
    if (value == null) {
      return 0;
    }
    return value.hashCode();
  }
}

final class Fetch {
  interface Reply extends java.io.Closeable {
    boolean ok();
  }

  boolean load(java.util.function.Supplier<Reply> call) throws java.io.IOException {
    Reply reply = null;
    try {
      reply = call.get();
      return reply.ok();
    } finally {
      if (reply != null) {
        reply.close();
      }
    }
  }
}
