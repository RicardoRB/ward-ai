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
Image("lamp").accessibility(label: Text("Lamp"))
Image(systemName: "bolt").accessibility(hidden: true)
Image("lamp", label: Text("Lamp"))
SwiftUI.Image("lamp")
HStack {
    Image("lamp")
}
.accessibilityElement(children: .combine)
.accessibilityLabel("Lamp")
Button(action: open) {
    Image("lamp")
}
.accessibilityLabel("Open")
NavigationLink(destination: Detail()) {
    Image("lamp")
    Text("Detail")
}
Label {
    Text("Lamp")
} icon: {
    Image("lamp")
}
