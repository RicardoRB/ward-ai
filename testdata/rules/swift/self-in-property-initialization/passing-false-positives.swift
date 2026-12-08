final class Cell: UIView {
    var inset: CGFloat = 8 {
        didSet {
            self.layoutMargins = UIEdgeInsets(top: inset, left: inset, bottom: inset, right: inset)
        }
    }
}
