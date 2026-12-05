#if !os(iOS) && DEBUG || TEST
let a = 1
#elseif os(macOS) || os(tvOS) && !SWIFT_PACKAGE
let a = 2
#endif
