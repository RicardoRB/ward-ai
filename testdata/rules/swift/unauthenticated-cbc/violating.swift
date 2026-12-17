func encrypt(key: [UInt8], iv: [UInt8], input: [UInt8]) {
    var moved = 0
    var out = [UInt8](repeating: 0, count: 64)
    CCCrypt(CCOperation(kCCEncrypt), CCAlgorithm(kCCAlgorithmAES), CCOptions(kCCOptionPKCS7Padding), key, 16, iv, input, input.count, &out, 64, &moved)
}
