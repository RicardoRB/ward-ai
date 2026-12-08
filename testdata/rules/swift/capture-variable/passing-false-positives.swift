class Cell {
    var imageHolder = UIImageView()
    func bind() {
        let work = { [weak imageHolder] in
            imageHolder?.image = nil
        }
        work()
    }
}
