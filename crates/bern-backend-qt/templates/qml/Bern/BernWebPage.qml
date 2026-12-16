// Bern Qt 6 optional QtWebEngine WebEngineView wrapper.
// Loaded on demand only when the application links Qt6WebEngineQuick.
import QtQuick
import QtWebEngine

WebEngineView {
    id: root

    signal titleUpdated(string title)
    signal urlUpdated(string url)
    signal loadStateChanged(bool loading, int progress)
    signal navigationRequested(string url, bool isMainFrame)

    function loadUrl(targetUrl) {
        url = targetUrl
    }

    function loadHtmlContent(html, baseUrl) {
        loadHtml(html, baseUrl ? baseUrl : "")
    }

    onTitleChanged: titleUpdated(title)
    onUrlChanged: urlUpdated(url.toString())
    onLoadingChanged: loadStateChanged(loading, loadProgress)
    onLoadProgressChanged: loadStateChanged(loading, loadProgress)

    onNavigationRequested: function(request) {
        root.navigationRequested(request.url.toString(), request.isMainFrame)
    }
}
