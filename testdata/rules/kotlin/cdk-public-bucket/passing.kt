package fixture

import software.amazon.awscdk.services.s3.Bucket

fun f(scope: Construct) {
    Bucket.Builder.create(scope, "a").publicReadAccess(false).build()
    Bucket.Builder.create(scope, "b").accessControl(BucketAccessControl.PRIVATE).build()
    BlockPublicAccess.Builder.create().blockPublicAcls(true).build()
    // Bucket.Builder.create(scope, "c").publicReadAccess(true).build()
    val text = "Bucket.Builder.create(scope, c).publicReadAccess(true)"
}
