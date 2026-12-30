struct Tile: View {
    var body: some View {
        Text("go").onTapGesture { run() }.accessibilityAddTraits(.isButton)
        Button("go") { run() }
        Text("x").onLongPressGesture { run() }
        // Text("go").onTapGesture { run() }
        Text("Text(\"go\").onTapGesture { run() }")
    }
}

struct Older: View {
    var body: some View {
        Text("a").onTapGesture { run() }.accessibility(addTraits: .isButton)
        Text("b").accessibilityAddTraits(.isButton).onTapGesture { run() }
        Text("c").accessibility(addTraits: .isButton).padding().onTapGesture { run() }
        Text("d").accessibilityHidden(true).onTapGesture(count: 2) { run() }
        VStack {
            Text("e").onTapGesture { run() }
        }
        .accessibility(removeTraits: .isImage)
    }
}
