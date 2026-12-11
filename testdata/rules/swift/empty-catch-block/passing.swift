func run() throws {}

func load() {
    do {
        try run()
    } catch let error {
        print(error)
    }
}
// } catch {}
let ward1032_0 = "} catch {}"
/*
func run() throws {}

func load() {
    do {
        try run()
    } catch {}
    do {
        try run()
    } catch let error {
        print(error)
    }
}
*/
let ward1032Block = """
func run() throws {}

func load() {
    do {
        try run()
    } catch {}
    do {
        try run()
    } catch let error {
        print(error)
    }
}
"""
