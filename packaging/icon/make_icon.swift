// NotFinder app icon generator. Draws the icon with CoreGraphics and writes a PNG.
//
//   swift packaging/icon/make_icon.swift <out.png> [--size N] [--logo]
//
// Default: a macOS app icon canvas (the squircle sits on Apple's 824/1024 grid
// with a soft drop shadow and transparent margins). --logo draws only the
// squircle, filling the canvas, for the README.
//
// The design: a white folder sliced in two by a glowing forward slash, the
// path separator, on a deep violet squircle. "A file manager, but not Finder."
// Run packaging/icon/build_icon.sh to regenerate AppIcon.icns and assets/logo.png.

import CoreGraphics
import Foundation
import ImageIO

// MARK: - Arguments

var outPath: String?
var size = 1024
var logoMode = false
var args = CommandLine.arguments.dropFirst().makeIterator()
while let arg = args.next() {
    switch arg {
    case "--size":
        guard let v = args.next(), let n = Int(v), n >= 16 else {
            fatalError("--size needs an integer >= 16")
        }
        size = n
    case "--logo":
        logoMode = true
    default:
        outPath = arg
    }
}
guard let outPath else {
    FileHandle.standardError.write("usage: make_icon.swift <out.png> [--size N] [--logo]\n".data(using: .utf8)!)
    exit(2)
}

// MARK: - Helpers

func rgb(_ hex: UInt32, _ alpha: CGFloat = 1) -> CGColor {
    CGColor(
        srgbRed: CGFloat((hex >> 16) & 0xFF) / 255,
        green: CGFloat((hex >> 8) & 0xFF) / 255,
        blue: CGFloat(hex & 0xFF) / 255,
        alpha: alpha)
}

let srgb = CGColorSpace(name: CGColorSpace.sRGB)!

func gradient(_ stops: [(CGFloat, CGColor)]) -> CGGradient {
    CGGradient(
        colorsSpace: srgb,
        colors: stops.map { $0.1 } as CFArray,
        locations: stops.map { $0.0 })!
}

let S = CGFloat(size)

// The squircle body in canvas pixels. Apple's macOS grid: an 824 pt body on a
// 1024 pt canvas, leaving room for the shadow.
let body: CGRect = logoMode
    ? CGRect(x: 0, y: 0, width: S, height: S)
    : CGRect(x: S * 100 / 1024, y: S * 100 / 1024, width: S * 824 / 1024, height: S * 824 / 1024)
let k = body.width

/// Point in body units (0...1, y down) to canvas pixels.
func P(_ x: CGFloat, _ y: CGFloat) -> CGPoint {
    CGPoint(x: body.minX + x * k, y: body.minY + y * k)
}
/// Length in body units to pixels.
func L(_ v: CGFloat) -> CGFloat { v * k }

/// Rounded rectangle with continuous ("squircle") corners: each corner is a
/// superellipse quadrant, which meets the straight edges with zero curvature,
/// so there is no visible kink where the corner starts.
func squircle(_ r: CGRect, extent: CGFloat, exponent n: CGFloat) -> CGPath {
    let path = CGMutablePath()
    let c = min(extent, r.width / 2, r.height / 2)
    let steps = 96
    // Corner centers and the direction of the corner from the center.
    let corners: [(CGPoint, CGFloat, CGFloat)] = [
        (CGPoint(x: r.maxX - c, y: r.minY + c), 1, -1),  // top right
        (CGPoint(x: r.maxX - c, y: r.maxY - c), 1, 1),  // bottom right
        (CGPoint(x: r.minX + c, y: r.maxY - c), -1, 1),  // bottom left
        (CGPoint(x: r.minX + c, y: r.minY + c), -1, -1),  // top left
    ]
    for (i, (center, sx, sy)) in corners.enumerated() {
        for s in 0...steps {
            // Sweep each corner from the edge before it to the edge after it.
            var t = CGFloat(s) / CGFloat(steps) * .pi / 2
            if i % 2 == 0 { t = .pi / 2 - t }
            let x = pow(cos(t), 2 / n) * c
            let y = pow(sin(t), 2 / n) * c
            let p = CGPoint(x: center.x + sx * x, y: center.y + sy * y)
            if i == 0 && s == 0 { path.move(to: p) } else { path.addLine(to: p) }
        }
    }
    path.closeSubpath()
    return path
}

/// Polygon with each vertex rounded by its own radius (works for concave
/// vertices as well).
func roundedPolygon(_ pts: [CGPoint], radii: [CGFloat]) -> CGPath {
    let path = CGMutablePath()
    let n = pts.count
    let last = pts[n - 1]
    path.move(to: CGPoint(x: (last.x + pts[0].x) / 2, y: (last.y + pts[0].y) / 2))
    for i in 0..<n {
        path.addArc(tangent1End: pts[i], tangent2End: pts[(i + 1) % n], radius: radii[i])
    }
    path.closeSubpath()
    return path
}

// MARK: - Canvas

guard
    let ctx = CGContext(
        data: nil, width: size, height: size, bitsPerComponent: 8, bytesPerRow: 0,
        space: srgb, bitmapInfo: CGImageAlphaInfo.premultipliedLast.rawValue)
else { fatalError("could not create a bitmap context") }
ctx.interpolationQuality = .high
ctx.setAllowsAntialiasing(true)
ctx.setShouldAntialias(true)
// Work in a y-down space. (Shadow offsets stay in device space: negative y is down.)
ctx.translateBy(x: 0, y: S)
ctx.scaleBy(x: 1, y: -1)

// MARK: - Squircle background

let shape = squircle(body, extent: L(0.32), exponent: 3.4)

if !logoMode {
    // Soft contact shadow under the tile, like the system icons.
    ctx.saveGState()
    ctx.setShadow(offset: CGSize(width: 0, height: -L(0.012)), blur: L(0.03), color: rgb(0x000000, 0.35))
    ctx.addPath(shape)
    ctx.setFillColor(rgb(0x2A1785))
    ctx.fillPath()
    ctx.restoreGState()
}

ctx.saveGState()
ctx.addPath(shape)
ctx.clip()
// Base: violet at the top to deep indigo at the bottom, slightly diagonal.
ctx.drawLinearGradient(
    gradient([(0, rgb(0x9A7BFF)), (0.45, rgb(0x6240F0)), (1, rgb(0x24116E))]),
    start: P(0.25, 0), end: P(0.75, 1), options: [.drawsBeforeStartLocation, .drawsAfterEndLocation])
// Light falling in from the top left.
ctx.drawRadialGradient(
    gradient([(0, rgb(0xFFFFFF, 0.28)), (1, rgb(0xFFFFFF, 0))]),
    startCenter: P(0.22, 0.0), startRadius: 0, endCenter: P(0.22, 0.0), endRadius: L(0.85), options: [])
// A warm bloom behind the slash, so the accent feels lit.
ctx.drawRadialGradient(
    gradient([(0, rgb(0xFF6B8B, 0.30)), (1, rgb(0xFF6B8B, 0))]),
    startCenter: P(0.52, 0.56), startRadius: 0, endCenter: P(0.52, 0.56), endRadius: L(0.5), options: [])
ctx.restoreGState()

// Hairline highlight along the top edge of the tile.
ctx.saveGState()
ctx.addPath(shape)
ctx.clip()
ctx.addPath(shape)
ctx.setLineWidth(L(0.012))
ctx.replacePathWithStrokedPath()
ctx.clip()
ctx.drawLinearGradient(
    gradient([(0, rgb(0xFFFFFF, 0.45)), (0.35, rgb(0xFFFFFF, 0.0)), (1, rgb(0x000000, 0.18))]),
    start: P(0.5, 0), end: P(0.5, 1), options: [])
ctx.restoreGState()

// MARK: - Folder geometry (body units, y down)

let left: CGFloat = 0.165
let right: CGFloat = 0.835
let tabTop: CGFloat = 0.245
let backTop: CGFloat = 0.315
let frontTop: CGFloat = 0.385
let bottom: CGFloat = 0.775
let tabEnd: CGFloat = 0.415  // where the tab's top edge ends
let tabFoot: CGFloat = 0.475  // where its slope meets the back panel

let backPanel = roundedPolygon(
    [P(left, tabTop), P(tabEnd, tabTop), P(tabFoot, backTop), P(right, backTop), P(right, bottom), P(left, bottom)],
    radii: [L(0.04), L(0.03), L(0.03), L(0.045), L(0.05), L(0.05)])
let frontPanel = CGPath(
    roundedRect: CGRect(origin: P(left, frontTop), size: CGSize(width: L(right - left), height: L(bottom - frontTop))),
    cornerWidth: L(0.05), cornerHeight: L(0.05), transform: nil)

// The slash: a line through the folder's center at 60 degrees.
let center = P(0.5, 0.515)
let angle: CGFloat = 60 * .pi / 180
let dir = CGPoint(x: cos(angle), y: -sin(angle))  // along the slash, up and to the right
let normal = CGPoint(x: sin(angle), y: cos(angle))  // across it, towards the right piece
let gapHalf = L(0.052)  // half width of the cut through the folder
let barHalf = L(0.034)  // half width of the glowing bar inside the cut
let slide = L(0.022)  // the right piece slides up along the cut

func offset(_ p: CGPoint, _ a: CGFloat, _ b: CGFloat) -> CGPoint {
    CGPoint(x: p.x + dir.x * a + normal.x * b, y: p.y + dir.y * a + normal.y * b)
}

/// Half-plane on one side of the cut (side -1: left piece, +1: right piece).
func halfPlane(_ side: CGFloat) -> CGPath {
    let far = L(2)
    let path = CGMutablePath()
    path.addLines(between: [
        offset(center, -far, side * gapHalf),
        offset(center, far, side * gapHalf),
        offset(center, far, side * far),
        offset(center, -far, side * far),
    ])
    path.closeSubpath()
    return path
}

func drawFolder() {
    ctx.addPath(backPanel)
    ctx.clip()
    ctx.drawLinearGradient(
        gradient([(0, rgb(0xE9E2FF)), (1, rgb(0xB9A8FF))]),
        start: P(0.5, tabTop), end: P(0.5, bottom), options: [])
    ctx.resetClip()
    // The front panel throws a faint shadow onto the back panel.
    ctx.saveGState()
    ctx.setShadow(offset: CGSize(width: 0, height: -L(0.006)), blur: L(0.02), color: rgb(0x2A1785, 0.35))
    ctx.addPath(frontPanel)
    ctx.setFillColor(rgb(0xFFFFFF))
    ctx.fillPath()
    ctx.restoreGState()
    ctx.saveGState()
    ctx.addPath(frontPanel)
    ctx.clip()
    ctx.drawLinearGradient(
        gradient([(0, rgb(0xFFFFFF)), (1, rgb(0xE6DFFF))]),
        start: P(0.5, frontTop), end: P(0.5, bottom), options: [])
    ctx.restoreGState()
}

// MARK: - Folder pieces

for side: CGFloat in [-1, 1] {
    ctx.saveGState()
    ctx.addPath(halfPlane(side))
    ctx.clip()
    if side > 0 {
        ctx.translateBy(x: dir.x * slide, y: dir.y * slide)
    }
    ctx.setShadow(offset: CGSize(width: 0, height: -L(0.016)), blur: L(0.04), color: rgb(0x150848, 0.45))
    ctx.beginTransparencyLayer(auxiliaryInfo: nil)
    ctx.setShadow(offset: .zero, blur: 0, color: nil)
    drawFolder()
    ctx.endTransparencyLayer()
    ctx.restoreGState()
}

// MARK: - The slash

let barLength = L(0.62)
let barStart = offset(center, -barLength / 2, 0)
let barEnd = offset(center, barLength / 2, 0)
let bar = CGMutablePath()
bar.move(to: barStart)
bar.addLine(to: barEnd)
let barShape = bar.copy(strokingWithWidth: barHalf * 2, lineCap: .round, lineJoin: .round, miterLimit: 10)

ctx.saveGState()
ctx.setShadow(offset: .zero, blur: L(0.06), color: rgb(0xFF4F7B, 0.85))
ctx.beginTransparencyLayer(auxiliaryInfo: nil)
ctx.addPath(barShape)
ctx.clip()
ctx.drawLinearGradient(
    gradient([(0, rgb(0xFF3D6E)), (0.55, rgb(0xFF7A4D)), (1, rgb(0xFFC94A))]),
    start: barStart, end: barEnd, options: [.drawsBeforeStartLocation, .drawsAfterEndLocation])
ctx.endTransparencyLayer()
ctx.restoreGState()

// A thin specular line on the bar's upper-left edge.
ctx.saveGState()
ctx.addPath(barShape)
ctx.clip()
let sheen = CGMutablePath()
sheen.move(to: offset(barStart, 0, -barHalf * 0.45))
sheen.addLine(to: offset(barEnd, 0, -barHalf * 0.45))
ctx.addPath(sheen)
ctx.setLineWidth(barHalf * 0.35)
ctx.setLineCap(.round)
ctx.setStrokeColor(rgb(0xFFFFFF, 0.35))
ctx.strokePath()
ctx.restoreGState()

// MARK: - Write PNG

guard let image = ctx.makeImage(),
    let dest = CGImageDestinationCreateWithURL(
        URL(fileURLWithPath: outPath) as CFURL, "public.png" as CFString, 1, nil)
else { fatalError("could not create \(outPath)") }
CGImageDestinationAddImage(dest, image, nil)
guard CGImageDestinationFinalize(dest) else { fatalError("could not write \(outPath)") }
