package fixture

import software.amazon.awscdk.services.s3.Bucket

fun f(scope: Construct) {
    Bucket.Builder.create(scope, "a").publicReadAccess(true).build()
    Bucket.Builder.create(scope, "b").accessControl(BucketAccessControl.PUBLIC_READ).build()
    BlockPublicAccess.Builder.create().blockPublicAcls(false).build()
    bucket.grantPublicAccess()
}
