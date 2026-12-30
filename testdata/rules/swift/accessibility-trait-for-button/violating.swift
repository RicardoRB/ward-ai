struct Tile: View {
    var body: some View {
        Text("go").onTapGesture { run() }
    }
}

struct Older: View {
    var body: some View {
        Text("a").accessibility(label: Text("a")).onTapGesture { run() }
        VStack {
            Text("b").accessibilityAddTraits(.isButton)
        }
        .onTapGesture { run() }
        Text("c").padding().onTapGesture { run() }.accessibility(identifier: "c")
    }
}
