func encrypt(key: [UInt8], input: [UInt8], iv: [UInt8]) {
    var moved = 0
    var out = [UInt8](repeating: 0, count: 64)
    CCCrypt(CCOperation(kCCEncrypt), CCAlgorithm(kCCAlgorithmAES), CCOptions(kCCOptionPKCS7Padding), key, 16, iv, input, input.count, &out, 64, &moved)
    // CCCrypt(0, 0, 0, key, 16, nil, input, input.count, &out, 64, &moved)
    let note = "CCCrypt(0, 0, 0, key, 16, nil, input, input.count, &out, 64, &moved)"
}
