import CryptoKit

func digest(_ data: Data) -> SHA256.Digest {
    return SHA256.hash(data: data)
}

// We moved away from Insecure.SHA1 and CC_MD5.
func note() -> String {
  /* Insecure.MD5 */
  let plain = "CC_MD5 is not used, Insecure.MD5 neither"
  let raw = #"\(Insecure.MD5)"#
  return plain + raw
}

@available(*, deprecated, message: "Insecure.MD5 and CC_SHA1 are weak")
func old() {}
