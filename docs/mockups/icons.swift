// Saves this Mac's file icons as PNGs for the mockups: icons.swift <folder>
// They belong to Apple, so they are made on demand and never committed.
import AppKit
import UniformTypeIdentifiers

let out = URL(fileURLWithPath: CommandLine.arguments[1])
let size = 256

func save(_ icon: NSImage, as name: String) throws {
    let bitmap = NSBitmapImageRep(
        bitmapDataPlanes: nil, pixelsWide: size, pixelsHigh: size, bitsPerSample: 8,
        samplesPerPixel: 4, hasAlpha: true, isPlanar: false, colorSpaceName: .deviceRGB,
        bytesPerRow: 0, bitsPerPixel: 0)!
    NSGraphicsContext.saveGraphicsState()
    NSGraphicsContext.current = NSGraphicsContext(bitmapImageRep: bitmap)
    icon.draw(in: NSRect(x: 0, y: 0, width: size, height: size))
    NSGraphicsContext.restoreGraphicsState()
    let png = bitmap.representation(using: .png, properties: [:])!
    try png.write(to: out.appendingPathComponent("\(name).png"))
}

let home = NSHomeDirectory()
let places = [
    "folder": "/usr", "hd": "/", "applications": "/Applications",
    "desktop": "\(home)/Desktop", "documents": "\(home)/Documents",
    "downloads": "\(home)/Downloads", "pictures": "\(home)/Pictures",
    "music": "\(home)/Music", "movies": "\(home)/Movies",
]
for (name, path) in places {
    try save(NSWorkspace.shared.icon(forFile: path), as: name)
}
// Another file type in a mockup: add its extension here and to KINDS in app.js.
for ext in ["pdf", "jpg", "png", "csv", "zip", "txt", "dmg", "md", "mov", "savedSearch"] {
    try save(NSWorkspace.shared.icon(for: UTType(filenameExtension: ext) ?? .data), as: ext)
}
