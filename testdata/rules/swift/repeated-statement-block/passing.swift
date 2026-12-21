import UIKit

final class Checkout: UIViewController {
    // Two copies of a long block are not a repeated block: the file holds it only twice.
    func twice(_ code: Int) {
        if code == 1 {
            title = "One"
            view.backgroundColor = .white
            navigationItem.largeTitleDisplayMode = .never
            navigationItem.hidesBackButton = true
            tick()
        } else if code == 2 {
            title = "Two"
            view.backgroundColor = .gray
            navigationItem.largeTitleDisplayMode = .always
            navigationItem.hidesBackButton = false
            tick()
        }
    }

    // Three blocks of the same length whose statements differ in name or kind are three blocks.
    func different(_ code: Int) {
        if code == 1 {
            title = "One"
            view.backgroundColor = .white
            navigationItem.hidesBackButton = true
            tick()
        } else if code == 2 {
            title = "Two"
            view.alpha = 0.5
            navigationItem.hidesBackButton = true
            tick()
        } else if code == 3 {
            title += "Three"
            view.backgroundColor = .white
            navigationItem.hidesBackButton = true
            tick()
        } else if code == 4 {
            title = "Four"
            view.backgroundColor = .white
            navigationItem.hidesBackButton = true
            tock()
        }
    }

    // Three copies of a block shorter than four statements.
    func short(_ code: Int) {
        if code == 1 {
            title = "One"
            view.backgroundColor = .white
            tick()
        } else if code == 2 {
            title = "Two"
            view.backgroundColor = .gray
            tick()
        } else if code == 3 {
            title = "Three"
            view.backgroundColor = .black
            tick()
        }
    }

    // A statement between the copies breaks the run: no four statements in a row repeat.
    func interleaved() {
        title = "One"
        view.backgroundColor = .white
        tick()
        log("a")
        navigationItem.hidesBackButton = true
        title = "Two"
        view.backgroundColor = .gray
        tick()
        log("b")
        navigationItem.hidesBackButton = false
        title = "Three"
        view.backgroundColor = .black
        tick()
        log("c")
        navigationItem.hidesBackButton = true
    }

    // A literal of another kind, or a different member name, makes another shape.
    func kinds(_ code: Int) {
        if code == 1 {
            title = "One"
            view.alpha = 0.5
            view.tintColor = .red
            tick()
        } else if code == 2 {
            title = "Two"
            view.alpha = 1
            view.tintColor = .red
            tick()
        } else if code == 3 {
            title = "Three"
            view.alpha = 0.5
            view.tintColor = .blue
            tick()
        }
    }

    // One statement shape repeated many times in a row, literals aside, is a list of like statements, not a pasted block.
    func counting() {
        count += 1
        count += 1
        count += 1
        count += 1
        count += 1
        count += 1
        count += 1
        count += 1
    }

    func listed(_ result: String) {
        XCTAssert(result.contains("users[0][pets][]=Zizek"))
        XCTAssert(result.contains("users[0][pets][]=Foo"))
        XCTAssert(result.contains("users[0][age]=23"))
        XCTAssert(result.contains("users[0][name]=Tanner"))
        XCTAssert(result.contains("users[0][dict][a]=1"))
        XCTAssert(result.contains("users[0][dict][b]=2"))
        XCTAssert(result.contains("users[1][age]=3"))
        XCTAssert(result.contains("users[1][name]=Ann"))
        XCTAssert(result.contains("users[1][dict][a]=4"))
        XCTAssert(result.contains("users[1][dict][b]=5"))
        XCTAssert(result.contains("users[2][age]=6"))
        XCTAssert(result.contains("users[2][name]=Bo"))
    }

    // The same words inside strings and comments are not statements.
    func texts() {
        let help = """
        title = "One"
        view.backgroundColor = .white
        tick()
        log("a")
        """
        // title = "One"
        // view.backgroundColor = .white
        // tick()
        // log("a")
        print(help)
    }
}
