final class Dashboard {
    // The receivers change place from one run to the next: it is not the same block.
    func mixed() {
        header.clear()
        header.append("a")
        footer.append("b")
        footer.render()
        footer.clear()
        header.append("c")
        footer.append("d")
        header.render()
        header.clear()
        footer.append("e")
        header.append("f")
        sidebar.render()
    }

    // A call of one kind on one object after another is a list, not a pasted block.
    func teardown() {
        header.invalidate()
        footer.invalidate()
        sidebar.invalidate()
        toolbar.invalidate()
        banner.invalidate()
        drawer.invalidate()
        overlay.invalidate()
        footnote.invalidate()
        caption.invalidate()
        badge.invalidate()
        spinner.invalidate()
        tooltip.invalidate()
    }

    // Type members are not receivers: the same calls on other types are other statements.
    func types() {
        Alpha.reset()
        Alpha.load()
        Alpha.start()
        Alpha.stop()
        Beta.reset()
        Beta.load()
        Beta.start()
        Beta.stop()
        Gamma.reset()
        Gamma.load()
        Gamma.start()
        Gamma.stop()
    }

    // What the calls are given differs, not only the objects.
    func arguments() {
        header.clear()
        header.append(title)
        header.pin(top)
        header.render()
        footer.clear()
        footer.append(subtitle)
        footer.pin(bottom)
        footer.render()
        sidebar.clear()
        sidebar.append(menu)
        sidebar.pin(left)
        sidebar.render()
    }
}
