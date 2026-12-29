// Opens a page in WebKit, which draws the pages in the Mac app, presses something in it and answers the file window
// after some seconds, as a person does. webkit.mjs builds and uses it.
// webkit <address> <file or folder to choose> <seconds the file window stays open> <script that presses> <condition that must come true>
// With "drop" in place of the script the file is pulled over the page and let go there.
import AppKit
import WebKit

let given = CommandLine.arguments
let (file, thinking, press, condition) = (URL(fileURLWithPath: given[2]), Double(given[3])!, given[4], given[5])
let patience = 20.0

/// What the system tells a view about something that is pulled over it. The pasteboard is its own, so the person's stays as it is.
final class Pulled: NSObject, NSDraggingInfo {
    let draggingPasteboard = NSPasteboard.withUniqueName(), draggingDestinationWindow: NSWindow?
    let draggingSourceOperationMask: NSDragOperation = .copy, draggingLocation = NSPoint(x: 300, y: 300), draggedImageLocation = NSPoint(x: 300, y: 300)
    let draggedImage: NSImage? = nil, draggingSource: Any? = nil, draggingSequenceNumber = 1, springLoadingHighlight: NSSpringLoadingHighlight = .none
    var draggingFormation: NSDraggingFormation = .default, animatesToDestination = false, numberOfValidItemsForDrop = 1

    init(_ file: URL, over window: NSWindow?) {
        draggingDestinationWindow = window
        let names = NSPasteboard.PasteboardType("NSFilenamesPboardType")
        draggingPasteboard.declareTypes([names, .fileURL], owner: nil)
        draggingPasteboard.setPropertyList([file.path], forType: names)
        draggingPasteboard.setString(file.absoluteString, forType: .fileURL)
    }

    func slideDraggedImage(to point: NSPoint) {}
    func resetSpringLoading() {}
    func enumerateDraggingItems(options: NSDraggingItemEnumerationOptions, for view: NSView?, classes: [AnyClass],
                                searchOptions: [NSPasteboard.ReadingOptionKey: Any], using block: (NSDraggingItem, Int, UnsafeMutablePointer<ObjCBool>) -> Void) {}
}

final class Person: NSObject, WKUIDelegate, WKNavigationDelegate {
    var asked = 0, began = false

    func webView(_ view: WKWebView, runOpenPanelWith parameters: WKOpenPanelParameters, initiatedByFrame frame: WKFrameInfo,
                 completionHandler choose: @escaping ([URL]?) -> Void) {
        asked += 1
        if file.hasDirectoryPath && !parameters.allowsDirectories { end("the file window lets nobody choose a folder") }
        DispatchQueue.main.asyncAfter(deadline: .now() + thinking) { choose([file]) }
    }

    func webView(_ view: WKWebView, didFinish navigation: WKNavigation!) {
        if began { return }
        began = true
        if press == "drop" { return drop(on: view) }
        view.callAsyncJavaScript(press, in: nil, in: .page) { if case .failure(let problem) = $0 { end("the press failed: \(problem)") } }
        look(view, until: Date() + thinking + patience)
    }

    /// The page is asked while the file moves over it. It takes the file only where it has said so.
    func drop(on view: WKWebView) {
        let pulled = Pulled(file, over: view.window)
        _ = view.draggingEntered(pulled)
        for i in 1...5 { DispatchQueue.main.asyncAfter(deadline: .now() + 0.3 * Double(i)) { _ = view.draggingUpdated(pulled) } }
        DispatchQueue.main.asyncAfter(deadline: .now() + 2) {
            if view.draggingUpdated(pulled) == [] { end("the page does not take what is pulled over it") }
            self.asked = 1
            _ = view.prepareForDragOperation(pulled) && view.performDragOperation(pulled)
            view.concludeDragOperation(pulled)
            self.look(view, until: Date() + patience)
        }
    }

    func look(_ view: WKWebView, until last: Date) {
        view.evaluateJavaScript("!!(\(condition))") { answer, _ in
            if answer as? Bool == true { end(nil) }
            if Date() > last { end(self.asked == 0 ? "no file window opened" : "the chosen file did not arrive") }
            DispatchQueue.main.asyncAfter(deadline: .now() + 0.2) { self.look(view, until: last) }
        }
    }
}

func end(_ problem: String?) -> Never {
    print(problem ?? "ok")
    exit(problem == nil ? 0 : 1)
}

NSApplication.shared.setActivationPolicy(.accessory)
let settings = WKWebViewConfiguration()
settings.websiteDataStore = .nonPersistent()
let view = WKWebView(frame: NSRect(x: 0, y: 0, width: 1200, height: 800), configuration: settings)
let person = Person()
view.uiDelegate = person
view.navigationDelegate = person
// behind all other windows: WebKit stops the clock of a page that is on no screen
let window = NSWindow(contentRect: view.frame, styleMask: [.titled], backing: .buffered, defer: false)
window.contentView = view
window.orderBack(nil)
view.load(URLRequest(url: URL(string: given[1])!))
NSApplication.shared.run()
