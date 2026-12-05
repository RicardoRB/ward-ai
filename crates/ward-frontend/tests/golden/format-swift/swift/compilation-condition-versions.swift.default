#if swift(>=3.2)
let modern = true
#elseif swift(<3)
let modern = false
#endif

#if compiler(>=5.9) && canImport(Foundation)
import Foundation
#endif

#if canImport(UIKit.UIView)
let hasView = true
#endif

#if targetEnvironment(simulator) || targetEnvironment(macCatalyst)
let simulated = true
#endif

#if swift(>=5.10.1)
let latest = true
#endif
