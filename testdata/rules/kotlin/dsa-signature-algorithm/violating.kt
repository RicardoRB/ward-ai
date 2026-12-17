import java.security.KeyPairGenerator
import java.security.Signature

fun sign(data: ByteArray): ByteArray {
    val signer = Signature.getInstance("SHA256withDSA")
    val plain = Signature.getInstance("DSA")
    val keys = KeyPairGenerator.getInstance("DSA")
    signer.update(data)
    return signer.sign()
}
