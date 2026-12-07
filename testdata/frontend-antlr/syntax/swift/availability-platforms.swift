func pick() -> Int {
    if #unavailable(iOS 26) {
        return 1
    }
    if #unavailable(iOS 26.0, macOS 15) {
        return 2
    }
    if #available(iOS 13, OSX 10.10, *) {
        return 3
    }
    if #available(macOSApplicationExtension 12, iOSApplicationExtension 15.1, *) {
        return 4
    }
    if #available(watchOS 8, tvOS 15, visionOS 1, macCatalyst 15, *) {
        return 5
    }
    guard #unavailable(OSXApplicationExtension 11) else {
        return 6
    }
    return 0
}

@available(OSX 10.10, iOS 13, *)
func modern() {}
