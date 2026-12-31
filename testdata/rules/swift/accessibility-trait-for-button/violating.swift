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

struct Other: View {
    var body: some View {
        Text("a").accessibilityAddTraits(.isHeader).onTapGesture { run() }
        Text("b").accessibility(removeTraits: .isImage).onTapGesture { run() }
        Text("c").accessibilityAddTraits(active ? .isButton : .isHeader).onTapGesture { run() }
    }
}

struct Shown: View {
    var body: some View {
        Text("a")
            .accessibilityHidden(false)
            .onTapGesture { run() }
    }
}
