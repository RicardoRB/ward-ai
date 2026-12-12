import CommonCrypto

func encrypt() {
    let algorithm = CCAlgorithm(kCCAlgorithmDES)
    let second = CCAlgorithm(kCCAlgorithmRC4)
    _ = (algorithm, second)
}
