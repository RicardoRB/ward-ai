import software.amazon.awscdk.services.s3.Bucket;

class Stack {
  Object bucket() {
    return Bucket.Builder.create(this, "safe").encryption(BucketEncryption.KMS_MANAGED).build();
  }

  Object volume() {
    return Volume.Builder.create(this, "disk").encrypted(true).build();
  }

  Object chosen(boolean on) {
    return Volume.Builder.create(this, "disk").encrypted(on).build();
  }
}

final class QuotedStorage {
  // Volume.Builder.create(this, "disk").encrypted(false)
  private String quoted = "Volume.Builder.create(this, \"disk\").encrypted(false)";
}
