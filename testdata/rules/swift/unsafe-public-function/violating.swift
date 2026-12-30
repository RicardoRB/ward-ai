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


typealias Handler = (UnsafeRawPointer) -> Void

public func mapped(_ pointers: [UnsafeRawPointer]) -> [AnyObject] {
  return pointers.map { Unmanaged<AnyObject>.fromOpaque($0).takeUnretainedValue() }
}

public func handled(_ raw: UnsafeRawPointer) {
  let handler: Handler = { _ = Unmanaged<AnyObject>.fromOpaque($0) }
  handler(raw)
}

public func ownContext(_ raw: UnsafeRawPointer) {
  register(RequestContext(release: { Unmanaged<AnyObject>.fromOpaque(raw).release() }))
}

public func besideACallback(_ raw: UnsafeRawPointer) -> AnyObject {
  let observe: CFRunLoopObserverCallBack = { _, _, info in
    guard let info else { return }
    _ = Unmanaged<AnyObject>.fromOpaque(info).takeUnretainedValue()
  }
  install(observe)
  return Unmanaged<AnyObject>.fromOpaque(raw).takeUnretainedValue()
}

public func nestedButCalledHere(_ raw: UnsafeRawPointer) -> AnyObject {
  func read(_ info: UnsafeRawPointer) -> AnyObject {
    return Unmanaged<AnyObject>.fromOpaque(info).takeUnretainedValue()
  }
  return read(raw)
}
