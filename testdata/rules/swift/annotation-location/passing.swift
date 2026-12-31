@objc
func fetch() {}

@available(iOS 15, *)
func load() {}
@objc func tap() {}
@Option(name: [.short, .long]) var count: Int
@Environment(\.dismiss) private var dismiss
@_spi(Internal) import Core
@Test(.enabled(if: check(), "reason"))
func gated() {}
@Option(transform: { Value($0) })
var value: Value
/*
@available(iOS 16, *) func old() {}
*/
let example = """
@available(iOS 16, *) func shown() {}
"""
func scope() {
    @Wrapped(1) var local = 2
}
