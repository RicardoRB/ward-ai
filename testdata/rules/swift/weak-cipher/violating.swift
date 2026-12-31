import CommonCrypto

func encrypt() {
    let algorithm = CCAlgorithm(kCCAlgorithmDES)
    let second = CCAlgorithm(kCCAlgorithmRC4)
    _ = (algorithm, second)
}

func compared(_ algorithm: CCAlgorithm, data: [UInt8]) throws {
  if algorithm == CCAlgorithm(kCCAlgorithmDES) { use(algorithm) }
  if algorithm != CCAlgorithm(kCCAlgorithmDES) { throw CipherError.broken }
  guard algorithm == CCAlgorithm(kCCAlgorithmRC2) else { throw CipherError.broken }
  if algorithm == CCAlgorithm(kCCAlgorithmRC4) {
    log(algorithm)
    throw CipherError.broken
  }
  if CCCrypt(0, CCAlgorithm(kCCAlgorithm3DES), 0) == kCCSuccess { throw CipherError.broken }
  if CCCrypt(0, CCAlgorithm(kCCAlgorithmDES), 0) == CCCryptorStatus(kCCSuccess) { throw CipherError.broken }
  if algorithm == CCAlgorithm(kCCAlgorithmDES) { throw CipherError.broken } else { start(CCAlgorithm(kCCAlgorithmDES)) }
  CCCrypt(0, CCAlgorithm(kCCAlgorithmDES), 0, data)
}

struct Ciphers {
    @Test(arguments: [kCCAlgorithmDES, kCCAlgorithmAES]) func c() {}
}
