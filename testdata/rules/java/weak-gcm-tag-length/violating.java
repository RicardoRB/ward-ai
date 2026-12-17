import javax.crypto.spec.GCMParameterSpec;

class Tags {
  GCMParameterSpec shortTag(byte[] nonce) {
    return new GCMParameterSpec(64, nonce);
  }

  GCMParameterSpec tinyTag(byte[] nonce) {
    return new GCMParameterSpec(32, nonce);
  }

  Object qualified(byte[] nonce) {
    return new javax.crypto.spec.GCMParameterSpec(80, nonce);
  }
}
