func encrypt(key: [UInt8], input: [UInt8]) {
    var moved = 0
    var out = [UInt8](repeating: 0, count: 64)
    CCCrypt(CCOperation(kCCEncrypt), CCAlgorithm(kCCAlgorithmAES), CCOptions(kCCOptionECBMode), key, 16, nil, input, input.count, &out, 64, &moved)
    let cipher = try AES(key: key, blockMode: ECB())
}
