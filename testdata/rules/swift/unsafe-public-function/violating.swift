public func reinterpret(_ value: UInt32) -> Float {
  return unsafeBitCast(value, to: Float.self)
}

open class Buffer {
  public func first(_ bytes: [UInt8]) -> UInt8 {
    return bytes.withUnsafeBytes { $0[0] }
  }
}

public func owner(_ raw: UnsafeRawPointer) -> AnyObject {
  return Unmanaged<AnyObject>.fromOpaque(raw).takeUnretainedValue()
}

public func force(_ value: Int?) -> Int {
  return value.unsafelyUnwrapped
}

public func scratch() -> Int {
  return withUnsafeTemporaryAllocation(of: Int.self, capacity: 4) { $0.count }
}

public func total(_ values: [Int]) -> Int {
  return values.withUnsafeBufferPointer { $0.count }
}

public func fill(_ values: inout [Int]) {
  values.withUnsafeMutableBufferPointer { $0[0] = 1 }
}
