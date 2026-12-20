// SPEC-0014 AC-11 fixture: an app with "unsaved changes" that refuses a
// normal quit with its own "Salvar alterações?" alert, and holds enough
// memory (default 3 GB, first argument in GB) to rank in Breathbar's top five.
//
// Build into a throwaway bundle (never into the repo), then launch:
//   D=<scratch>/QuitFixture.app; mkdir -p "$D/Contents/MacOS"
//   swiftc -O scripts/manual/quit-fixture.swift -o "$D/Contents/MacOS/QuitFixture"
//   plutil -create xml1 "$D/Contents/Info.plist"
//   plutil -insert CFBundleIdentifier -string dev.breathbar.quitfixture "$D/Contents/Info.plist"
//   plutil -insert CFBundleExecutable -string QuitFixture "$D/Contents/Info.plist"
//   plutil -insert CFBundleName -string QuitFixture "$D/Contents/Info.plist"
//   open -n "$D" --args 3
import AppKit

final class Delegate: NSObject, NSApplicationDelegate {
    var held: UnsafeMutableRawPointer?
    var window: NSWindow?

    func applicationDidFinishLaunching(_ note: Notification) {
        let gb = CommandLine.arguments.dropFirst().first.flatMap(Double.init) ?? 3
        let bytes = Int(gb * 1_073_741_824)
        let block = UnsafeMutableRawPointer.allocate(byteCount: bytes, alignment: 4096)
        // Touch every page with varied data so it is resident and compresses poorly.
        var seed: UInt64 = 0x9E37_79B9_7F4A_7C15
        let words = block.bindMemory(to: UInt64.self, capacity: bytes / 8)
        for i in stride(from: 0, to: bytes / 8, by: 4) {
            seed = seed &* 6_364_136_223_846_793_005 &+ 1_442_695_040_888_963_407
            words[i] = seed
        }
        held = block
        let w = NSWindow(
            contentRect: NSRect(x: 200, y: 200, width: 360, height: 120),
            styleMask: [.titled, .miniaturizable], backing: .buffered, defer: false)
        w.title = "QuitFixture — documento sem salvar"
        w.isDocumentEdited = true
        w.makeKeyAndOrderFront(nil)
        window = w
        NSLog("QuitFixture: pid %d holds %.1f GB", getpid(), gb)
    }

    // A normal quit (terminate(), Cmd-Q) asks first and, unanswered, stays.
    func applicationShouldTerminate(_ sender: NSApplication) -> NSApplication.TerminateReply {
        NSLog("QuitFixture: asked to quit")
        NSApp.activate()
        let alert = NSAlert()
        alert.messageText = "Salvar alterações?"
        alert.informativeText = "O documento do QuitFixture tem alterações sem salvar."
        alert.addButton(withTitle: "Cancelar")
        alert.addButton(withTitle: "Não salvar")
        return alert.runModal() == .alertSecondButtonReturn ? .terminateNow : .terminateCancel
    }
}

let app = NSApplication.shared
let delegate = Delegate()
app.delegate = delegate
app.setActivationPolicy(.regular)
app.run()
