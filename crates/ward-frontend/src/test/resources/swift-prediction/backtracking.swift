import SwiftUI

struct V: View {
    var body: some View {
        Text("a")
    }
    var count: Int {
        get { 1 }
        set { }
    }
}
func h() async throws {
    let x = await a + b
    let y = try? load()
    let z = flag ? x : y
    view.frame?.size = .zero
}
