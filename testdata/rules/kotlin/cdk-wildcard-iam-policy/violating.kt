package fixture

import software.amazon.awscdk.services.s3.Bucket

fun f() {
    PolicyStatement.Builder.create().actions(listOf("*")).resources(listOf("*")).build()
}
