infix operator .~: AssignmentPrecedence
infix operator |>: AdditionPrecedence

func lensed(a: Int, b: Int, c: Bool) {
    _ = a .~ true
    _ = a |> b .~ c
    _ = (1 ... 3).map { $0 }
    _ = (0 ..< 3).count
    let x = a .. b
    let name = user.name
    let alias: Int = .zero
}
