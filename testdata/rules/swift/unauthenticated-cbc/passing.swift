func encrypt(key: SymmetricKey, input: Data) throws -> Data {
    return try AES.GCM.seal(input, using: key).combined!
}
// CCCrypt(0, 0, 0, key, 16, iv, input, 4, &out, 64, &moved)
let note = "CCCrypt(0, 0, 0, key, 16, iv, input, 4, &out, 64, &moved)"
