import java.security.KeyPairGenerator
import java.security.Signature

fun sign(data: ByteArray): ByteArray {
    val signer = Signature.getInstance("SHA256withECDSA")
    val edwards = Signature.getInstance("Ed25519")
    val keys = KeyPairGenerator.getInstance("RSA")
    val note = "Signature.getInstance(\"DSA\")"
    // Signature.getInstance("SHA256withDSA") is the old call
    signer.update(data)
    return signer.sign()
}
