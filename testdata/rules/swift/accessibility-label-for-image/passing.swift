struct Logo: View {
    var body: some View {
        Image("logo").accessibilityLabel("Logo")
        Image("decor").resizable().accessibilityHidden(true)
        Image(decorative: "line")
        Image(name)
        // Image("logo")
        Text("Image(\"logo\")")
    }
}
struct Row: View {
    var body: some View {
        HStack {
            Image(systemName: "person.fill")
            Text(name)
        }
        Label { Text("Spot") } icon: { Image(systemName: "box.truck") }
    }
}
