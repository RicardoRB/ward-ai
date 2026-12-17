func makeKey() {
    let parameters: [String: Any] = [
        kSecAttrKeyType as String: kSecAttrKeyTypeRSA,
        kSecAttrKeySizeInBits as String: 1024,
    ]
    SecKeyCreateRandomKey(parameters as CFDictionary, nil)
}
