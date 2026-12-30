class Foo {
  @IBInspectable private var x: Int
}
class Foo {
  @IBInspectable private var x: String?
}
class Foo {
  @IBInspectable private var count: Int = 0
}
class Foo {
  private var notInspectable = 0
}
class Qualified {
  @IBInspectable var count: Swift.Int = 0
  @IBInspectable var width: CoreGraphics.CGFloat = 0
  @IBInspectable var title: Swift.String?
  @IBInspectable var tint: UIKit.UIColor?
}
extension Qualified {
  @IBInspectable var computed: CGFloat {
    get { 0 }
    set {}
  }
}
class Observed {
  @IBInspectable var tint: UIColor? {
    didSet {}
  }
  @IBInspectable var image: UIImage!
}
