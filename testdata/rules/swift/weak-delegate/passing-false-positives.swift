final class Scene: NSObject {
    private var appDelegate: AppOwner? {
        UIApplication.shared.delegate as? AppOwner
    }
}
