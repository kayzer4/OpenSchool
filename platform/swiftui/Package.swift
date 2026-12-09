// swift-tools-version: 5.9
import PackageDescription

let package = Package(
    name: "OpenSchoolViews",
    platforms: [
        .iOS(.v16),
        .macOS(.v13)
    ],
    products: [
        .library(name: "OpenSchoolViews", targets: ["OpenSchoolViews"])
    ],
    targets: [
        .target(name: "OpenSchoolViews")
    ]
)
