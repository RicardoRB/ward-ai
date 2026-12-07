import SwiftUI

struct Panel: View {
    @SwiftUI.Environment(\.dismiss) var dismiss
    @Kit.Stored var count: Int
    @Kit.Stored(name: "level") var level: Int

    var body: some View {
        Text("panel")
    }
}
