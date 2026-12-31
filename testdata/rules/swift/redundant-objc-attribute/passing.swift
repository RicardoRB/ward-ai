class Screen {
    @IBAction func tapped() {}
    @objc func other() {}
}
// @objc @IBAction func tapped() {}
let ward1032_0 = "@objc @IBAction func tapped() {}"
class Panel {
    @objc(customTap:) @IBAction func tapped(_ sender: Any) {}
    @objc(setTitle) @IBInspectable var title: String = ""
    @objc @NSCopying var copy: NSString = ""
    @objc private func hidden() {}
}
