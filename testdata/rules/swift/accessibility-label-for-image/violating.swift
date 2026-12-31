struct Logo: View {
    var body: some View {
        Image("logo")
        Image(systemName: "star").resizable()
    }
}
Image("seal").accessibility(identifier: "seal")
var badge: some View { Image("seal") }
