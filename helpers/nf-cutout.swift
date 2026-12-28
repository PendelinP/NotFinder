// nf-cutout: NotFinder's background-removal helper
// (docs/specs/26-scripts-and-image-tools.md "Remove Background").
//
//   nf-cutout <input image> <output.png>
//
// Loads the image with Core Image (EXIF orientation applied), asks Vision
// for the foreground instance mask (the technology behind macOS's own
// "Remove Background"), keeps every detected subject at the original
// image size (not cropped) and writes the result as a PNG with a
// transparent background.
//
// Success: exit status 0, nothing on stdout. Failure: one line on stderr
// (JSON with a text that NotFinder translates, see `Message`) and a non-zero
// exit status:
//   1  cannot read the input        4  could not render or encode the PNG
//   2  needs macOS 14 or later      5  Vision error
//   3  no foreground subject found 64  usage
//
// The Vision request needs macOS 14; the helper itself builds for the
// app's minimum macOS and checks at run time. Built by
// packaging/make_app.sh as a universal binary next to the app's main
// executable. Written from scratch for NotFinder.

import CoreImage
import Foundation
import Vision

/// A failure for NotFinder to show. The text is English; a value stands
/// where its name is in braces, so that NotFinder can translate the text
/// (docs/specs/42-languages.md).
struct Message: Encodable {
    let text: String
    let values: [String: String]
}

func text(_ english: String, _ values: [String: String] = [:]) -> Message {
    return Message(text: english, values: values)
}

func fail(_ message: Message, code: Int32) -> Never {
    let line = (try? JSONEncoder().encode(message)) ?? Data(message.text.utf8)
    FileHandle.standardError.write(line + Data("\n".utf8))
    exit(code)
}

func fail(_ message: String, code: Int32) -> Never {
    FileHandle.standardError.write((message + "\n").data(using: .utf8)!)
    exit(code)
}

func loadImage(_ url: URL) -> CIImage {
    guard let input = CIImage(contentsOf: url, options: [.applyOrientationProperty: true])
    else {
        fail(
            text("cannot read the image “{name}”", ["name": url.lastPathComponent]), code: 1)
    }
    // Images read from files start at the origin; make sure of it so the
    // mask (generated at the image's size) lines up.
    let image = input.transformed(
        by: CGAffineTransform(
            translationX: -input.extent.origin.x, y: -input.extent.origin.y))
    if image.extent.isEmpty || image.extent.isInfinite {
        fail(
            text("cannot read the image “{name}”", ["name": url.lastPathComponent]), code: 1)
    }
    return image
}

@available(macOS 14.0, *)
func foregroundMask(of image: CIImage) -> CIImage {
    let handler = VNImageRequestHandler(ciImage: image, options: [:])
    let request = VNGenerateForegroundInstanceMaskRequest()
    do {
        try handler.perform([request])
    } catch {
        fail(
            text(
                "Vision couldn't analyse the image: {reason}",
                ["reason": error.localizedDescription]), code: 5)
    }
    guard let observation = request.results?.first, !observation.allInstances.isEmpty
    else {
        fail(text("no foreground subject found"), code: 3)
    }
    do {
        let mask = try observation.generateScaledMaskForImage(
            forInstances: observation.allInstances, from: handler)
        return CIImage(cvPixelBuffer: mask)
    } catch {
        fail(
            text(
                "Vision couldn't build the mask: {reason}",
                ["reason": error.localizedDescription]), code: 5)
    }
}

/// The subjects of `image` on a transparent background, same size.
func cutOut(_ image: CIImage, mask: CIImage) -> CIImage {
    guard let blend = CIFilter(name: "CIBlendWithMask") else {
        fail(text("could not render the image (CIBlendWithMask is missing)"), code: 4)
    }
    blend.setValue(image, forKey: kCIInputImageKey)
    blend.setValue(CIImage.empty(), forKey: kCIInputBackgroundImageKey)
    blend.setValue(mask, forKey: kCIInputMaskImageKey)
    guard let output = blend.outputImage?.cropped(to: image.extent) else {
        fail(text("could not render the image"), code: 4)
    }
    return output
}

func writePNG(_ image: CIImage, colorSpace source: CGColorSpace?, to url: URL) {
    let rgb = source.flatMap { $0.model == .rgb ? $0 : nil }
    let colorSpace = rgb ?? CGColorSpace(name: CGColorSpace.sRGB)!
    let context = CIContext(options: [.workingColorSpace: colorSpace])
    do {
        try context.writePNGRepresentation(
            of: image, to: url, format: .RGBA8, colorSpace: colorSpace)
    } catch {
        fail(
            text(
                "could not write the PNG: {reason}",
                ["reason": error.localizedDescription]), code: 4)
    }
}

let arguments = CommandLine.arguments
guard arguments.count == 3 else {
    fail("usage: nf-cutout <input image> <output.png>", code: 64)
}
let inputURL = URL(fileURLWithPath: arguments[1])
let outputURL = URL(fileURLWithPath: arguments[2])

if #available(macOS 14.0, *) {
    let image = loadImage(inputURL)
    let mask = foregroundMask(of: image)
    writePNG(cutOut(image, mask: mask), colorSpace: image.colorSpace, to: outputURL)
    exit(0)
} else {
    fail(text("Remove Background needs macOS 14 or later"), code: 2)
}
