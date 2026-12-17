func encrypt(key: [UInt8], input: [UInt8], iv: [UInt8]) {
    let cipher = try AES(key: key, blockMode: CBC(iv: iv))
    // let option = kCCOptionECBMode
    let note = "kCCOptionECBMode and ECB()"
}
