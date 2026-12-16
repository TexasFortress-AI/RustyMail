// Draws the Local Mail app icon and writes Resources/AppIcon.icns.
//
//   swift scripts/make-icon.swift [--preview <folder>]
//
// The icon is drawn here, in code, so it can be changed and regenerated: there is no other
// source file. Each size is drawn at its own pixel size, and the two smallest use a pixel-aligned
// drawing so the mark still reads at 16 pixels.
//
// It is the sibling of the Local Messages icon and is built the same way, in the same
// colours: the teal-to-blue tile, one white shape, and the same magnifying glass inside it
// in the tile's own blue. Local Messages is a speech bubble, for messages you can search;
// Local Mail is an envelope, for mail you can search. The envelope's flap is drawn lightly
// behind the glass so the glass stays the mark.
import AppKit
import CoreGraphics
import Foundation
import ImageIO
import UniformTypeIdentifiers

let colors = CGColorSpace(name: CGColorSpace.sRGB)!
func color(_ red: CGFloat, _ green: CGFloat, _ blue: CGFloat, _ alpha: CGFloat = 1) -> CGColor {
    CGColor(colorSpace: colors, components: [red / 255, green / 255, blue / 255, alpha])!
}

/// Draws into a square context `size` pixels on a side. All measurements are on Apple's
/// 1024-point icon grid, where the tile is 824 points wide and centred.
func draw(in context: CGContext, size: CGFloat) {
    let small = size <= 32
    let tiny = size == 16
    // Core Graphics measures a shadow in pixels whatever the drawing scale, so shadows are scaled by hand.
    let unit = size / 1024
    context.scaleBy(x: unit, y: unit)

    // The tile, with the soft shadow macOS icons sit on.
    let tile = CGPath(roundedRect: CGRect(x: 100, y: 100, width: 824, height: 824),
                      cornerWidth: 186, cornerHeight: 186, transform: nil)
    context.saveGState()
    context.setShadow(offset: CGSize(width: 0, height: -10 * unit), blur: 22 * unit, color: color(0, 0, 0, 0.30))
    context.addPath(tile)
    context.setFillColor(color(47, 110, 224))
    context.fillPath()
    context.restoreGState()

    context.saveGState()
    context.addPath(tile)
    context.clip()
    // Teal at the top left, running to blue at the bottom right: the Local Messages colours.
    let fill = CGGradient(colorsSpace: colors,
                          colors: [color(44, 214, 196), color(40, 158, 226), color(52, 92, 224)] as CFArray,
                          locations: [0, 0.5, 1])!
    context.drawLinearGradient(fill, start: CGPoint(x: 180, y: 924), end: CGPoint(x: 844, y: 100), options: [])
    // A faint light from above, so the tile does not look flat beside other icons.
    let light = CGGradient(colorsSpace: colors, colors: [color(255, 255, 255, 0.22), color(255, 255, 255, 0)] as CFArray,
                           locations: [0, 1])!
    context.drawLinearGradient(light, start: CGPoint(x: 512, y: 924), end: CGPoint(x: 512, y: 520), options: [])
    context.restoreGState()

    // A 10 × 8 pt envelope at 16 pt keeps both edges on whole pixels at 1x and 2x.
    // At larger sizes, leave a little more colour around the white silhouette.
    let body = small ? CGRect(x: 192, y: 256, width: 640, height: 512)
                     : CGRect(x: 224, y: 290, width: 576, height: 444)
    let radius: CGFloat = small ? 104 : 90
    let envelope = CGPath(roundedRect: body, cornerWidth: radius, cornerHeight: radius, transform: nil)
    context.saveGState()
    if !small { context.setShadow(offset: CGSize(width: 0, height: -12 * unit), blur: 30 * unit, color: color(10, 40, 110, 0.28)) }
    context.addPath(envelope)
    context.setFillColor(color(255, 255, 255))
    context.fillPath()
    context.restoreGState()

    // Its flap: two light strokes from the top corners, meeting below the middle.
    let apex = CGPoint(x: body.midX, y: body.midY - (small ? 46 : 36))
    context.saveGState()
    context.addPath(envelope)
    context.clip()
    context.move(to: CGPoint(x: body.minX - 40, y: body.maxY + 26))
    context.addLine(to: apex)
    context.addLine(to: CGPoint(x: body.maxX + 40, y: body.maxY + 26))
    context.setStrokeColor(small ? color(127, 174, 236) : color(150, 188, 240))
    context.setLineWidth(tiny ? 60 : (small ? 48 : 32))
    context.setLineJoin(.round)
    context.strokePath()
    context.restoreGState()

    // The magnifying glass on it, in the tile's own blue: the same glass as Local Messages.
    let ink = color(41, 98, 214)
    // Balance the handle against the lens. Leave white space between the tip
    // and the bottom of the envelope, especially at menu and list sizes.
    let centre = CGPoint(x: body.midX - 32, y: body.midY + (small ? 32 : 36))
    let ring: CGFloat = small ? 108 : 94
    let stroke: CGFloat = tiny ? 82 : (small ? 70 : 50)
    let reach = (ring + stroke / 2 - 4) * 0.7071
    let length: CGFloat = small ? 80 : 90
    let handleStart = CGPoint(x: centre.x + reach, y: centre.y - reach)
    let handleEnd = CGPoint(x: centre.x + reach + length, y: centre.y - reach - length)
    // A white edge around the glass and a white lens, so the flap stops cleanly at it.
    let edge: CGFloat = tiny ? 16 : (small ? 20 : 22)
    context.setLineCap(.round)
    context.setFillColor(color(255, 255, 255))
    context.fillEllipse(in: CGRect(x: centre.x - ring - stroke / 2 - edge, y: centre.y - ring - stroke / 2 - edge,
                                   width: (ring + stroke / 2 + edge) * 2, height: (ring + stroke / 2 + edge) * 2))
    if edge > 0 {
        context.setStrokeColor(color(255, 255, 255))
        context.setLineWidth(stroke + 4 + edge * 2)
        context.move(to: handleStart)
        context.addLine(to: handleEnd)
        context.strokePath()
    }
    context.setStrokeColor(ink)
    context.setLineWidth(stroke)
    context.strokeEllipse(in: CGRect(x: centre.x - ring, y: centre.y - ring, width: ring * 2, height: ring * 2))
    // The handle, down and to the right.
    context.setLineWidth(stroke + 4)
    context.move(to: handleStart)
    context.addLine(to: handleEnd)
    context.strokePath()
}

func png(size: Int) -> Data {
    let context = CGContext(data: nil, width: size, height: size, bitsPerComponent: 8, bytesPerRow: 0, space: colors,
                            bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)!
    draw(in: context, size: CGFloat(size))
    let data = NSMutableData()
    let destination = CGImageDestinationCreateWithData(data, UTType.png.identifier as CFString, 1, nil)!
    CGImageDestinationAddImage(destination, context.makeImage()!, nil)
    CGImageDestinationFinalize(destination)
    return data as Data
}

let root = URL(fileURLWithPath: CommandLine.arguments[0]).deletingLastPathComponent().deletingLastPathComponent()
let arguments = CommandLine.arguments.dropFirst()
if let flag = arguments.firstIndex(of: "--preview"), let folder = arguments.dropFirst(flag - arguments.startIndex + 1).first {
    let target = URL(fileURLWithPath: folder, isDirectory: true)
    try FileManager.default.createDirectory(at: target, withIntermediateDirectories: true)
    for size in [16, 32, 64, 128, 256, 1024] {
        try png(size: size).write(to: target.appendingPathComponent("icon-\(size).png"))
    }
    print("Wrote previews to \(target.path)")
    exit(0)
}

let iconset = FileManager.default.temporaryDirectory.appendingPathComponent("LocalMail-\(UUID().uuidString).iconset")
try FileManager.default.createDirectory(at: iconset, withIntermediateDirectories: true)
defer { try? FileManager.default.removeItem(at: iconset) }
for points in [16, 32, 128, 256, 512] {
    try png(size: points).write(to: iconset.appendingPathComponent("icon_\(points)x\(points).png"))
    try png(size: points * 2).write(to: iconset.appendingPathComponent("icon_\(points)x\(points)@2x.png"))
}
let output = root.appendingPathComponent("Resources/AppIcon.icns")
let tool = Process()
tool.executableURL = URL(fileURLWithPath: "/usr/bin/iconutil")
tool.arguments = ["-c", "icns", iconset.path, "-o", output.path]
try tool.run()
tool.waitUntilExit()
guard tool.terminationStatus == 0 else { fatalError("iconutil failed") }
print("Wrote \(output.path)")
