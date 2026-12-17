import software.amazon.awscdk.services.s3.Bucket;

class Stack {
  Object open() {
    return Bucket.Builder.create(this, "open").publicReadAccess(true).build();
  }

  Object acl() {
    return Bucket.Builder.create(this, "acl").accessControl(BucketAccessControl.PUBLIC_READ).build();
  }

  Object unblocked() {
    return BlockPublicAccess.Builder.create().blockPublicAcls(false).build();
  }

  void grant(Bucket bucket) {
    bucket.grantPublicAccess();
  }
}
