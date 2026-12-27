// nf-cloud: NotFinder's cloud helper (docs/specs/23-cloud-drives.md).
//
//   nf-cloud download <file>   fetch an online-only file
//   nf-cloud evict <file>      remove the local copy of an iCloud Drive file
//   nf-cloud sync <folder>     start the provider's app if needed, re-read the folder
//   nf-cloud status <folder>   count the folder's items still transferring
//
// Success: exit status 0 and one JSON line on stdout. Failure: one
// human-readable line on stderr and a non-zero exit status.
//
// The blocking Foundation / File Provider calls run on a worker thread
// while the main thread enforces a deadline: 300 s for third-party
// downloads, 30 s otherwise. NOTFINDER_CLOUD_TIMEOUT (seconds) overrides it.
//
// Built by packaging/make_app.sh as a universal binary next to the app's
// main executable. Written from scratch for NotFinder.

import AppKit
import Foundation

// MARK: - Output

func jsonString(_ s: String) -> String {
    var out = "\""
    for scalar in s.unicodeScalars {
        switch scalar {
        case "\"": out += "\\\""
        case "\\": out += "\\\\"
        case "\n": out += "\\n"
        case "\r": out += "\\r"
        case "\t": out += "\\t"
        default:
            if scalar.value < 0x20 {
                out += String(format: "\\u%04x", scalar.value)
            } else {
                out.unicodeScalars.append(scalar)
            }
        }
    }
    return out + "\""
}

func succeed(_ fields: [(String, String)] = []) -> Never {
    var parts = ["\"ok\":true"]
    for (key, value) in fields {
        parts.append("\(jsonString(key)):\(value)")
    }
    print("{" + parts.joined(separator: ",") + "}")
    exit(0)
}

/// The language of NotFinder's interface, which shows the failures.
let german = ProcessInfo.processInfo.environment["NOTFINDER_LANGUAGE"] == "de"

func text(_ english: String, de: String) -> String {
    return german ? de : english
}

func fail(_ message: String, code: Int32 = 1) -> Never {
    FileHandle.standardError.write((message + "\n").data(using: .utf8)!)
    exit(code)
}

// MARK: - Paths and providers

func isICloud(_ path: String) -> Bool {
    return path.contains("/Library/Mobile Documents/")
}

struct Provider {
    let name: String
    let folderPrefix: String
    let bundleIDs: [String]
}

let knownProviders = [
    Provider(name: "Dropbox", folderPrefix: "Dropbox", bundleIDs: ["com.getdropbox.dropbox"]),
    Provider(
        name: "OneDrive", folderPrefix: "OneDrive",
        bundleIDs: ["com.microsoft.OneDrive", "com.microsoft.OneDrive-mac"]),
    Provider(name: "Google Drive", folderPrefix: "GoogleDrive", bundleIDs: ["com.google.drivefs"]),
    Provider(name: "Box", folderPrefix: "Box", bundleIDs: ["com.box.desktop"]),
]

/// The provider of a ~/Library/CloudStorage/<Provider>-<account>/... path.
func provider(for path: String) -> Provider? {
    guard let range = path.range(of: "/Library/CloudStorage/") else { return nil }
    let rest = path[range.upperBound...]
    let store = rest.split(separator: "/", maxSplits: 1).first.map(String.init) ?? ""
    let head = store.split(separator: "-", maxSplits: 1).first.map(String.init) ?? store
    return knownProviders.first { $0.folderPrefix.caseInsensitiveCompare(head) == .orderedSame }
}

// MARK: - Deadline

/// Run `work` on a worker thread; exit with a timeout message if it takes
/// longer than `seconds`.
func withDeadline(_ seconds: Double, _ work: @escaping () -> Void) -> Never {
    let limit = ProcessInfo.processInfo.environment["NOTFINDER_CLOUD_TIMEOUT"]
        .flatMap(Double.init) ?? seconds
    let thread = Thread {
        work()
        // `work` ends by calling succeed() or fail(); reaching here is a bug.
        fail("nf-cloud: internal error")
    }
    thread.stackSize = 8 << 20
    thread.start()
    let deadline = Date(timeIntervalSinceNow: limit)
    while Date() < deadline {
        RunLoop.current.run(mode: .default, before: min(deadline, Date(timeIntervalSinceNow: 0.1)))
    }
    fail(
        text(
            "timed out talking to the cloud provider",
            de: "Der Cloud-Anbieter hat nicht rechtzeitig geantwortet"), code: 124)
}

// MARK: - Commands

/// Read a file through a coordinated read so the File Provider extension
/// materialises it. Reads in chunks to keep memory flat.
func coordinatedRead(_ url: URL) -> String? {
    var failure: String?
    var coordinationError: NSError?
    NSFileCoordinator(filePresenter: nil).coordinate(
        readingItemAt: url, options: [], error: &coordinationError
    ) { readURL in
        do {
            let handle = try FileHandle(forReadingFrom: readURL)
            defer { try? handle.close() }
            while true {
                let chunk = handle.readData(ofLength: 1 << 20)
                if chunk.isEmpty { break }
            }
        } catch {
            failure = error.localizedDescription
        }
    }
    if let error = coordinationError {
        return error.localizedDescription
    }
    return failure
}

func download(_ path: String) -> Never {
    let url = URL(fileURLWithPath: path)
    guard FileManager.default.fileExists(atPath: path) else {
        fail(
            text(
                "“\(url.lastPathComponent)” doesn't exist",
                de: "„\(url.lastPathComponent)“ gibt es nicht"))
    }
    if isICloud(path) {
        withDeadline(30) {
            do {
                try FileManager.default.startDownloadingUbiquitousItem(at: url)
                succeed([("started", "true")])
            } catch {
                fail(error.localizedDescription)
            }
        }
    }
    withDeadline(300) {
        if let error = coordinatedRead(url) {
            fail(error)
        }
        succeed()
    }
}

func evict(_ path: String) -> Never {
    let url = URL(fileURLWithPath: path)
    guard isICloud(path) else {
        fail(
            text(
                "Freeing up space is only supported for iCloud Drive here; use the provider's app",
                de: "Speicherplatz freigeben geht hier nur bei iCloud Drive. Verwende die App des Anbieters"
            ))
    }
    withDeadline(30) {
        do {
            try FileManager.default.evictUbiquitousItem(at: url)
            succeed()
        } catch {
            fail(error.localizedDescription)
        }
    }
}

func isRunning(_ provider: Provider) -> Bool {
    return provider.bundleIDs.contains {
        !NSRunningApplication.runningApplications(withBundleIdentifier: $0).isEmpty
    }
}

/// Start the provider's app in the background. Returns an error message.
func launch(_ provider: Provider) -> String? {
    let workspace = NSWorkspace.shared
    guard
        let appURL = provider.bundleIDs.lazy.compactMap({
            workspace.urlForApplication(withBundleIdentifier: $0)
        }).first
    else {
        return text(
            "\(provider.name) isn't installed, so this folder can't sync",
            de: "\(provider.name) ist nicht installiert, daher wird dieser Ordner nicht synchronisiert")
    }
    let done = DispatchSemaphore(value: 0)
    var failure: String?
    let configuration = NSWorkspace.OpenConfiguration()
    configuration.activates = false
    configuration.addsToRecentItems = false
    configuration.hides = true
    workspace.openApplication(at: appURL, configuration: configuration) { _, error in
        failure = error.map {
            text(
                "\(provider.name) couldn't be started: \($0.localizedDescription)",
                de: "\(provider.name) konnte nicht gestartet werden: \($0.localizedDescription)")
        }
        done.signal()
    }
    if done.wait(timeout: .now() + 15) == .timedOut {
        return text(
            "\(provider.name) couldn't be started (no answer)",
            de: "\(provider.name) konnte nicht gestartet werden (keine Antwort)")
    }
    return failure
}

func sync(_ path: String) -> Never {
    let url = URL(fileURLWithPath: path)
    var isDir: ObjCBool = false
    guard FileManager.default.fileExists(atPath: path, isDirectory: &isDir), isDir.boolValue
    else {
        fail(
            text(
                "“\(url.lastPathComponent)” isn't a folder",
                de: "„\(url.lastPathComponent)“ ist kein Ordner"))
    }
    var launched: String?
    if let provider = provider(for: path), !isRunning(provider) {
        if let error = launch(provider) {
            fail(error)
        }
        launched = provider.name
    }
    // A coordinated read of the listing makes the File Provider daemon
    // re-enumerate the folder. Bounded to about 15 s.
    let done = DispatchSemaphore(value: 0)
    Thread {
        var error: NSError?
        NSFileCoordinator(filePresenter: nil).coordinate(
            readingItemAt: url, options: [], error: &error
        ) { readURL in
            _ = try? FileManager.default.contentsOfDirectory(
                at: readURL, includingPropertiesForKeys: nil)
        }
        done.signal()
    }.start()
    _ = done.wait(timeout: .now() + 15)
    if let name = launched {
        succeed([("launched", jsonString(name))])
    }
    succeed([("launched", "null")])
}

func status(_ path: String) -> Never {
    let url = URL(fileURLWithPath: path)
    withDeadline(30) {
        let keys: [URLResourceKey] = [
            .ubiquitousItemIsDownloadingKey, .ubiquitousItemIsUploadingKey,
        ]
        let children: [URL]
        do {
            children = try FileManager.default.contentsOfDirectory(
                at: url, includingPropertiesForKeys: keys, options: [.skipsHiddenFiles])
        } catch {
            fail(error.localizedDescription)
        }
        var busy = 0
        for child in children where child.lastPathComponent != "Icon\r" {
            guard let values = try? child.resourceValues(forKeys: Set(keys)) else { continue }
            if values.ubiquitousItemIsDownloading == true || values.ubiquitousItemIsUploading == true {
                busy += 1
            }
        }
        succeed([("busy", String(busy))])
    }
}

// MARK: - Main

let args = CommandLine.arguments
guard args.count == 3 else {
    fail("usage: nf-cloud download|evict|sync|status <path>", code: 2)
}
let path = args[2]
switch args[1] {
case "download": download(path)
case "evict": evict(path)
case "sync": sync(path)
case "status": status(path)
default: fail("unknown command “\(args[1])”", code: 2)
}
