class Signature {
    companion object {
        fun getInstance(name: String) = name
    }
}

fun sign() = Signature.getInstance("SHA256withDSA")
