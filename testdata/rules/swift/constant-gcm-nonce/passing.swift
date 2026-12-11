func seal(key: SymmetricKey, message: Data, stored: Data) throws -> Data {
    let random = AES.GCM.Nonce()
    let loaded = try AES.GCM.Nonce(data: stored)
    let derived = try AES.GCM.Nonce(data: Data(counterBytes))
    // let zero = try AES.GCM.Nonce(data: Data(repeating: 0, count: 12))
    let note = "AES.GCM.Nonce(data: Data(repeating: 0, count: 12))"
    return try AES.GCM.seal(message, using: key, nonce: random).combined!
}
