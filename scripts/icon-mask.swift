// Cuts a square picture to the shape of a macOS app icon: a rounded square of 824 px
// centered in a transparent canvas of 1024, as Apple's icon grid draws it.
//
// swift scripts/icon-mask.swift <input.png> <output.png>
import AppKit

let arguments = CommandLine.arguments
guard arguments.count == 3,
      let input = NSImage(contentsOfFile: arguments[1]) else {
    FileHandle.standardError.write("usage: icon-mask.swift <input.png> <output.png>\n".data(using: .utf8)!)
    exit(1)
}
let canvas = 1024
let side: CGFloat = 824
let radius: CGFloat = 185
guard let bitmap = NSBitmapImageRep(
    bitmapDataPlanes: nil, pixelsWide: canvas, pixelsHigh: canvas,
    bitsPerSample: 8, samplesPerPixel: 4, hasAlpha: true, isPlanar: false,
    colorSpaceName: .deviceRGB, bytesPerRow: 0, bitsPerPixel: 0),
    let context = NSGraphicsContext(bitmapImageRep: bitmap) else {
    exit(1)
}
NSGraphicsContext.saveGraphicsState()
NSGraphicsContext.current = context
context.imageInterpolation = .high
let margin = (CGFloat(canvas) - side) / 2
let rect = NSRect(x: margin, y: margin, width: side, height: side)
NSBezierPath(roundedRect: rect, xRadius: radius, yRadius: radius).addClip()
input.draw(in: rect, from: .zero, operation: .copy, fraction: 1)
NSGraphicsContext.restoreGraphicsState()
guard let png = bitmap.representation(using: .png, properties: [:]) else {
    exit(1)
}
try png.write(to: URL(fileURLWithPath: arguments[2]))
