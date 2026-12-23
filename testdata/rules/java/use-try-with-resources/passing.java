import java.io.InputStream;

final class Closer {
  void drain(InputStream in) throws Exception {
    try (InputStream stream = in) {
      stream.read();
    }
  }
  void hold(Holder holder) {
    try {
      holder.hashCode();
    } finally {
      holder.close();
    }
  }
  static final class Holder {
    void close() {
    }
  }
}

final class Borrower {
  private InputStream stream;

  void ofAnotherObject(Borrower other) throws Exception {
    try {
      other.hashCode();
    } finally {
      other.stream.close();
    }
  }

  void ownField() throws Exception {
    try {
      stream.read();
    } finally {
      stream.close();
      this.stream.close();
    }
  }
}
