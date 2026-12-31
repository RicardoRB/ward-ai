use super::{Edit, Step, pair, run};

/// #1414: what keeps a declaration public is read from the summaries of the other files and of the
/// package manifest, which a warm run reads from the cache.
#[test]
fn swift_public_accessibility_follows_the_interface_of_the_other_files() {
    const PACKAGE: &str = "// swift-tools-version:5.9\nimport PackageDescription\n\nlet package = Package(\n    name: \"Shop\",\n    targets: [\n        .target(name: \"Core\"),\n        .executableTarget(name: \"App\", dependencies: [\"Core\"]),\n    ]\n)\n";
    const LIBRARY: &str = "// swift-tools-version:5.9\nimport PackageDescription\n\nlet package = Package(\n    name: \"Shop\",\n    products: [.library(name: \"Core\", targets: [\"Core\"])],\n    targets: [\n        .target(name: \"Core\"),\n        .executableTarget(name: \"App\", dependencies: [\"Core\"]),\n    ]\n)\n";
    const TILL: &str = "public struct Till {\n    public func open() {}\n}\n";
    let files = vec![
        pair("Package.swift", PACKAGE),
        pair("Sources/App/main.swift", "import Core\n\nlet till = Till()\ntill.open()\n"),
        pair("Sources/Core/Till.swift", TILL),
        pair("Sources/Core/Coin.swift", "public struct Coin {}\n"),
        pair("Sources/Core/Count.swift", "func count() {\n    _ = Coin()\n}\n"),
    ];
    let write = |name, path, text| Step { name, edits: vec![Edit::Write(path, text)], analysed: None };
    run(
        "swift",
        "**/*.swift",
        "swift.redundant-public-accessibility",
        files,
        vec![
            write("summary", "Sources/Core/Till.swift", "public struct Till {\n    public func open() {}\n    public func take(_ coin: Coin) {}\n}\n"),
            write("base", "Sources/Core/Till.swift", TILL),
            write("library", "Package.swift", LIBRARY),
            write("package", "Package.swift", PACKAGE),
        ],
    );
}
