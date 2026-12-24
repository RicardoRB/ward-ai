import SwiftUI
struct Editor: View {
  @FocusState<Int?>.Binding var focus: Int?
  var body: some View { Text("a") }
}
