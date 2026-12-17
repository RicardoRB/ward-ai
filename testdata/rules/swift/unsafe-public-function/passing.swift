// public func reinterpret(_ value: UInt32) -> Float { unsafeBitCast(value, to: Float.self) }
private func reinterpret(_ value: UInt32) -> Float {
  return unsafeBitCast(value, to: Float.self)
}

func internalReinterpret(_ value: UInt32) -> Float {
  return unsafeBitCast(value, to: Float.self)
}

public func convert(_ value: UInt32) -> Float {
  return Float(bitPattern: value)
}

public func note() -> String {
  return "unsafeBitCast(value, to: Float.self)"
}
