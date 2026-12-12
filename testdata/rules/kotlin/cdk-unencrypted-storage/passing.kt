package fixture

import software.amazon.awscdk.services.s3.Bucket

fun f(scope: Construct) {
    Bucket.Builder.create(scope, "a").encryption(BucketEncryption.S3_MANAGED).build()
    Volume.Builder.create(scope, "b").encrypted(true).build()
    DatabaseInstance.Builder.create(scope, "c").storageEncrypted(true).build()
    // Volume.Builder.create(scope, "d").encrypted(false).build()
    val text = "Volume.Builder.create(scope, d).encrypted(false)"
}
