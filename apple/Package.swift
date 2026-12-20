// swift-tools-version: 6.0
import PackageDescription

let package = Package(
    name: "WysEditor",
    platforms: [
        .iOS(.v18),
        .macOS(.v14),
    ],
    products: [
        .library(name: "WysEditor", targets: ["WysEditor"]),
    ],
    targets: [
        .binaryTarget(
            name: "WysFFI",
            path: "Vendor/WysFFI.xcframework"
        ),
        .target(
            name: "CWys",
            dependencies: ["WysFFI"],
            path: "Sources/CWys",
            publicHeadersPath: "include"
        ),
        .target(
            name: "WysEditor",
            dependencies: ["CWys"]
        ),
        .testTarget(
            name: "WysEditorTests",
            dependencies: ["WysEditor"]
        ),
    ]
)
