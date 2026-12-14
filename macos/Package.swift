// swift-tools-version: 6.0
import PackageDescription

// The Mac app: a native window around the RustyMail server. RustyMailShell holds
// everything that can be tested without a window; RustyMail is the app itself.
let package = Package(
    name: "RustyMail",
    platforms: [.macOS(.v14)],
    products: [.executable(name: "RustyMail", targets: ["RustyMail"])],
    targets: [
        .target(name: "RustyMailShell"),
        .executableTarget(name: "RustyMail", dependencies: ["RustyMailShell"]),
        .testTarget(name: "RustyMailShellTests", dependencies: ["RustyMailShell"])
    ],
    swiftLanguageModes: [.v5]
)
