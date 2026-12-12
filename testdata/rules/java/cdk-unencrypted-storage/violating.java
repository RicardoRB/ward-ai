import software.amazon.awscdk.services.s3.Bucket;

class Stack {
  Object bucket() {
    return Bucket.Builder.create(this, "plain").encryption(BucketEncryption.UNENCRYPTED).build();
  }

  Object volume() {
    return Volume.Builder.create(this, "disk").encrypted(false).build();
  }

  Object database() {
    return DatabaseCluster.Builder.create(this, "db").storageEncrypted(false).build();
  }
}
