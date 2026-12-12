func run(context: JSContext, webView: WKWebView, name: String) {
    context.evaluateScript("greet('\(name)')")
    webView.evaluateJavaScript("setName('\(name)')", completionHandler: nil)
}
