import software.amazon.awscdk.services.s3.Bucket;

class Stack {
  Object closed() {
    return Bucket.Builder.create(this, "closed").publicReadAccess(false).build();
  }

  Object private_() {
    return Bucket.Builder.create(this, "private").accessControl(BucketAccessControl.PRIVATE).build();
  }

  Object blocked() {
    return BlockPublicAccess.Builder.create().blockPublicAcls(true).build();
  }
}

final class QuotedBucket {
  // Bucket.Builder.create(this, "open").publicReadAccess(true)
  private String quoted = "Bucket.Builder.create(this, \"open\").publicReadAccess(true)";
}
