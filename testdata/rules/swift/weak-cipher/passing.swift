import CommonCrypto
import CryptoKit

func encrypt(_ data: Data, key: SymmetricKey) throws -> Data? {
    let algorithm = CCAlgorithm(kCCAlgorithmAES)
    _ = algorithm
    return try AES.GCM.seal(data, using: key).combined
}

// kCCAlgorithmDES was removed.
func refuse(_ algorithm: CCAlgorithm) throws -> String {
  if algorithm == CCAlgorithm(kCCAlgorithmDES) { throw CipherError.broken }
  guard algorithm != CCAlgorithm(kCCAlgorithmRC4) else { throw CipherError.broken }
  return "kCCAlgorithmRC4 is refused"
}

@available(*, deprecated, message: "kCCAlgorithmDES is weak")
func old() {}
