import SwiftUI

let count = 1

@available(iOS 17, *)
#Preview("Name") {
    Text("Hello")
}

struct Card {
    @available(iOS 17, *)
    #Preview("Inside") {
        Text("Hello")
    }

    public #warning("later")
}

@MainActor
#Preview {
    Text("Last")
}
