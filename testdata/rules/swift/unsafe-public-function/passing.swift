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

public func watch(_ box: Box) {
  let info = Unmanaged.passUnretained(box).toOpaque()
  var context = CFRunLoopObserverContext(
    version: 0,
    info: info,
    retain: { info in
      _ = Unmanaged<Box>.fromOpaque(info!).retain()
      return info
    },
    release: { info in Unmanaged<Box>.fromOpaque(info!).release() },
    copyDescription: nil
  )
  let observe: CFRunLoopObserverCallBack = { _, _, info in
    guard let info else { return }
    _ = Unmanaged<Box>.fromOpaque(info).takeUnretainedValue()
  }
  install(observe, &context)
}

public func watchByName(_ box: Box) {
  func changed(_ info: UnsafeMutableRawPointer?) {
    _ = Unmanaged<Box>.fromOpaque(info!).takeUnretainedValue()
  }
  let callback: @convention(c) (UnsafeMutableRawPointer?) -> Void = changed
  install(callback)
}

public func written(_ box: Box) {
  let cb: @convention(c) (UnsafeRawPointer) -> Void = { q in _ = Unmanaged<Box>.fromOpaque(q) }
  install(cb)
}

public final class Monitor {
  public func start() {
    var context = SCNetworkReachabilityContext(
      version: 0, info: Unmanaged.passUnretained(self).toOpaque(), retain: nil, release: nil, copyDescription: nil)
    let changed: SCNetworkReachabilityCallBack = { _, _, info in
      _ = Unmanaged<Monitor>.fromOpaque(info!).takeUnretainedValue()
    }
    SCNetworkReachabilitySetCallback(reachability, changed, &context)
  }
}
