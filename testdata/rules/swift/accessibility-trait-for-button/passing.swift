struct Tile: View {
    var body: some View {
        Text("go").onTapGesture { run() }.accessibilityAddTraits(.isButton)
        Button("go") { run() }
        Text("x").onLongPressGesture { run() }
        // Text("go").onTapGesture { run() }
        Text("Text(\"go\").onTapGesture { run() }")
    }
}
