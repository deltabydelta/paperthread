// Opens a page in WebKit, which draws the pages in the Mac app, presses something in it and answers the file window
// after some seconds, as a person does. webkit.mjs builds and uses it.
// webkit <address> <file to choose> <seconds the file window stays open> <script that presses> <condition that must come true>
import AppKit
import WebKit

let given = CommandLine.arguments
let (file, thinking, press, condition) = (URL(fileURLWithPath: given[2]), Double(given[3])!, given[4], given[5])
let patience = 20.0

final class Person: NSObject, WKUIDelegate, WKNavigationDelegate {
    var asked = 0, began = false

    func webView(_ view: WKWebView, runOpenPanelWith parameters: WKOpenPanelParameters, initiatedByFrame frame: WKFrameInfo,
                 completionHandler choose: @escaping ([URL]?) -> Void) {
        asked += 1
        DispatchQueue.main.asyncAfter(deadline: .now() + thinking) { choose([file]) }
    }

    func webView(_ view: WKWebView, didFinish navigation: WKNavigation!) {
        if began { return }
        began = true
        view.callAsyncJavaScript(press, in: nil, in: .page) { if case .failure(let problem) = $0 { end("the press failed: \(problem)") } }
        look(view, until: Date() + thinking + patience)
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
