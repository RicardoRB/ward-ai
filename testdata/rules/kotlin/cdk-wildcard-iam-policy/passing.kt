package fixture

import software.amazon.awscdk.services.s3.Bucket

fun f() {
    PolicyStatement.Builder.create().actions(listOf("s3:GetObject")).resources(listOf("*")).build()
    PolicyStatement.Builder.create().actions(listOf("*")).resources(listOf("arn:aws:s3:::bucket/*")).build()
    // PolicyStatement.Builder.create().actions(listOf("*")).resources(listOf("*")).build()
    val text = "PolicyStatement.Builder.create().actions(listOf(\"*\")).resources(listOf(\"*\"))"
}
