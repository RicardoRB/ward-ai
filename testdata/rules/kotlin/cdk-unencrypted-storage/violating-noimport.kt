package fixture

fun f(scope: Construct) {
    Bucket.Builder.create(scope, "a").encryption(BucketEncryption.UNENCRYPTED).build()
    Volume.Builder.create(scope, "b").encrypted(false).build()
    DatabaseInstance.Builder.create(scope, "c").storageEncrypted(false).build()
}
