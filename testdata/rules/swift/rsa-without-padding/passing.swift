func encrypt(key: SecKey, data: CFData) {
    let a = SecKeyCreateEncryptedData(key, .rsaEncryptionOAEPSHA256, data, nil)
    let b = SecKeyCreateEncryptedData(key, kSecKeyAlgorithmRSAEncryptionOAEPSHA256, data, nil)
    // let c = SecKeyAlgorithm.rsaEncryptionRaw
    let note = "kSecKeyAlgorithmRSAEncryptionRaw"
}
