import javax.crypto.spec.GCMParameterSpec;

class Tags {
  GCMParameterSpec full(byte[] nonce) {
    return new GCMParameterSpec(128, nonce);
  }

  GCMParameterSpec minimum(byte[] nonce) {
    return new GCMParameterSpec(96, nonce);
  }

  GCMParameterSpec chosen(int bits, byte[] nonce) {
    return new GCMParameterSpec(bits, nonce);
  }
}

final class QuotedTagLength {
  // return new GCMParameterSpec(64, nonce);
  private String quoted = "return new GCMParameterSpec(64, nonce);";
}
