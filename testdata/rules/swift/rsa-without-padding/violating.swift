func encrypt(key: SecKey, data: CFData) {
    let a = SecKeyCreateEncryptedData(key, .rsaEncryptionRaw, data, nil)
    let b = SecKeyCreateEncryptedData(key, SecKeyAlgorithm.rsaEncryptionRaw, data, nil)
    let c = SecKeyCreateEncryptedData(key, kSecKeyAlgorithmRSAEncryptionRaw, data, nil)
}
