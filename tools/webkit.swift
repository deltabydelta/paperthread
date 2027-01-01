// Opens a page in WebKit, which draws the pages in the Mac app, presses something in it and answers the file window
// after some seconds, as a person does. webkit.mjs builds and uses it.
// webkit <address> <file or folder to choose> <seconds the file window stays open> <script that presses> <condition that must come true>
// With "drop" in place of the script the file is pulled over the page and let go there.
// The script has hands: webkit.messageHandlers.hand.postMessage({key, command}) and ({mouse: "down", "move" or "up", x, y}).
// They reach this window only, never the system. PICTURE=file.png keeps a picture of the page at the end.
import AppKit
import WebKit

let given = CommandLine.arguments
let (file, thinking, press, condition) = (URL(fileURLWithPath: given[2]), Double(given[3])!, given[4], given[5])
let patience = 20.0
/// The mouse buttons that the hand of the script holds down, as AppKit counts them: 1 is the left one.
var held: UInt = 0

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

final class Person: NSObject, WKUIDelegate, WKNavigationDelegate, WKScriptMessageHandler {
    var asked = 0, began = false

    func userContentController(_ controller: WKUserContentController, didReceive message: WKScriptMessage) {
        guard let wish = message.body as? [String: Any], let window = message.webView?.window else { return }
        let now = ProcessInfo.processInfo.systemUptime
        if let key = wish["key"] as? String {
            let codes: [String: UInt16] = ["c": 8, "i": 34, "l": 37, "u": 32, "z": 6, ",": 43, "\r": 36, "\u{1b}": 53], command = wish["command"] as? Bool == true
            for type in [NSEvent.EventType.keyDown, .keyUp] {
                let event = NSEvent.keyEvent(with: type, location: .zero, modifierFlags: command ? .command : [], timestamp: now, windowNumber: window.windowNumber,
                                             context: nil, characters: key, charactersIgnoringModifiers: key, isARepeat: false, keyCode: codes[key] ?? 0)!
                if command && type == .keyDown { _ = window.performKeyEquivalent(with: event) } else { window.sendEvent(event) }
            }
        }
        if let mouse = wish["mouse"] as? String, let x = wish["x"] as? Double, let y = wish["y"] as? Double {
            // to the view itself: a window that is not in front takes the first press for the wish to come forward
            let event = { type in NSEvent.mouseEvent(with: type, location: NSPoint(x: x, y: view.frame.height - y), modifierFlags: [], timestamp: now, windowNumber: window.windowNumber,
                                                     context: nil, eventNumber: 0, clickCount: 1, pressure: mouse == "up" ? 0 : 1)! }
            if mouse == "down" { held = 1 } else if mouse == "up" { held = 0 }
            switch mouse {
            case "down": view.mouseDown(with: event(.leftMouseDown))
            case "up": view.mouseUp(with: event(.leftMouseUp))
            case "right": view.rightMouseDown(with: event(.rightMouseDown)); view.rightMouseUp(with: event(.rightMouseUp))
            default: view.mouseDragged(with: event(.leftMouseDragged))
            }
        }
    }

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
            if answer as? Bool == true { return self.leave(view, nil) }
            if Date() > last { return self.leave(view, file.path == "/" ? "it did not happen" : self.asked == 0 ? "no file window opened" : "the chosen file did not arrive") }
            DispatchQueue.main.asyncAfter(deadline: .now() + 0.2) { self.look(view, until: last) }
        }
    }
}

extension Person {
    func leave(_ view: WKWebView, _ problem: String?) {
        guard let place = ProcessInfo.processInfo.environment["PICTURE"] else { end(problem) }
        view.takeSnapshot(with: nil) { picture, _ in
            if let data = picture?.tiffRepresentation, let bits = NSBitmapImageRep(data: data) { try? bits.representation(using: .png, properties: [:])?.write(to: URL(fileURLWithPath: place)) }
            end(problem)
        }
    }
}

func end(_ problem: String?) -> Never {
    print(problem ?? "ok")
    exit(problem == nil ? 0 : 1)
}

// WebKit asks the system which buttons are down, and that is the mouse of the person. A click of theirs while the hand lets go hid
// the end of a drag from the page. So this program answers with its own hand.
if let buttons = class_getClassMethod(NSEvent.self, NSSelectorFromString("pressedMouseButtons")) {
    let ours: @convention(block) (AnyObject) -> UInt = { _ in held }
    method_setImplementation(buttons, imp_implementationWithBlock(ours))
}
NSApplication.shared.setActivationPolicy(.accessory)
let settings = WKWebViewConfiguration()
settings.websiteDataStore = .nonPersistent()
let person = Person()
settings.userContentController.add(person, name: "hand")
let view = WKWebView(frame: NSRect(x: 0, y: 0, width: 1200, height: 800), configuration: settings)
view.uiDelegate = person
view.navigationDelegate = person
// behind all other windows. WebKit draws no page that others cover, so here it must not look for that.
let covered = "windowOcclusionDetectionEnabled"
if view.responds(to: NSSelectorFromString("_setWindowOcclusionDetectionEnabled:")) { view.setValue(false, forKey: covered) }
let window = NSWindow(contentRect: view.frame, styleMask: [.titled], backing: .buffered, defer: false)
window.contentView = view
window.orderBack(nil)
window.makeFirstResponder(view)
view.load(URLRequest(url: URL(string: given[1])!))
NSApplication.shared.run()
