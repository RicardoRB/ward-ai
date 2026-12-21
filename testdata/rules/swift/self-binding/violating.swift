func run() {
    fetch { [weak self] in
        guard let strongSelf = self else { return }
        if let me = self { me.done() }
        if var holder = self { holder.done() }
    }
}
func backtickedOther() {
    fetch { [weak self] in
        guard let `me` = self else { return }
        me.done()
    }
}
