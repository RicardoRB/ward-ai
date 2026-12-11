func seal(key: SymmetricKey, message: Data) throws -> Data {
    let zero = try AES.GCM.Nonce(data: Data(repeating: 0, count: 12))
    let fixed = try AES.GCM.Nonce(data: Data([1, 2, 3, 4, 5, 6, 7, 8, 9, 10, 11, 12]))
    let text = try ChaChaPoly.Nonce(data: Data("123456789012".utf8))
    let counted = try AES.GCM.Nonce(data: Data(count: 12))
    return try AES.GCM.seal(message, using: key, nonce: zero).combined!
}
