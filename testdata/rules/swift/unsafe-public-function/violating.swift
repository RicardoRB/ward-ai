public func reinterpret(_ value: UInt32) -> Float {
  return unsafeBitCast(value, to: Float.self)
}

open class Buffer {
  public func first(_ bytes: [UInt8]) -> UInt8 {
    return bytes.withUnsafeBytes { $0[0] }
  }
}
