final class Dashboard {
    func build() {
        header.clear()
        header.append("a")
        header.append("b")
        header.render()
        footer.clear()
        footer.append("c")
        footer.append("d")
        footer.render()
        sidebar.clear()
        sidebar.append("e")
        sidebar.append("f")
        sidebar.render()
    }

    func wire() {
        let first = makeRow()
        first.title = "a"
        first.action = run
        stack.add(first)
        let second = makeRow()
        second.title = "b"
        second.action = run
        stack.add(second)
        let third = makeRow()
        third.title = "c"
        third.action = run
        stack.add(third)
    }
}
