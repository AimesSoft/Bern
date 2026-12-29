// Bern Qt 6 optional QtWebEngine WebEngineView wrapper.
// Loaded on demand only when the application links Qt6WebEngineQuick.
import QtQuick
import QtWebEngine

WebEngineView {
    id: root

    Accessible.role: Accessible.Document
    Accessible.name: ""

    // Dedicated off-the-record profile by default so the global default
    // WebEngineProfile is never polluted before C++ binds its per-view profile.
    profile: WebEngineProfile {
        offTheRecord: true
    }

    signal titleUpdated(string title)
    signal urlUpdated(string url)
    signal loadStateChanged(bool loading, int progress)
    signal navigationRequested(string url, bool isMainFrame)
    signal closeRequested()

    function loadUrl(targetUrl) {
        url = targetUrl
    }

    function loadHtmlContent(html, baseUrl) {
        loadHtml(html, baseUrl ? baseUrl : "")
    }

    function stopLoading() {
        stop()
    }

    property string closeSelector: ""
    property string initScriptSource: ""

    function rebuildUserScripts() {
        var scripts = []
        if (root.closeSelector && root.closeSelector.length > 0) {
            scripts.push({
                name: "bern-close-on",
                sourceCode: "document.addEventListener('click',function(e){var t=e.target;if(t&&t.closest&&t.closest("
                    + JSON.stringify(root.closeSelector)
                    + ")){e.stopPropagation();e.preventDefault();location.href='bern-web-page://close'}},true);",
                injectionPoint: WebEngineScript.DocumentCreation,
                worldId: WebEngineScript.ApplicationWorld, // Isolated world (1)
                runsOnSubFrames: false
            })
        }
        if (root.initScriptSource && root.initScriptSource.length > 0) {
            scripts.push({
                name: "bern-init-script",
                sourceCode: root.initScriptSource,
                injectionPoint: WebEngineScript.DocumentCreation,
                worldId: WebEngineScript.MainWorld,
                runsOnSubFrames: false
            })
        }
        root.userScripts.collection = scripts
    }

    function applyCloseSelector(selector) {
        root.closeSelector = selector || ""
        root.rebuildUserScripts()
    }

    function applyInitScript(script) {
        root.initScriptSource = script || ""
        root.rebuildUserScripts()
    }

    onTitleChanged: titleUpdated(title)
    onUrlChanged: urlUpdated(url.toString())
    onLoadingChanged: loadStateChanged(loading, loadProgress)
    onLoadProgressChanged: loadStateChanged(loading, loadProgress)

    onNavigationRequested: function(request) {
        var target = request.url.toString()
        root.navigationRequested(target, request.isMainFrame)
        if (target.startsWith("bern-web-page:")) {
            request.action = WebEngineNavigationRequest.IgnoreRequest
            root.closeRequested()
            return
        }
        var lower = target.toLowerCase()
        if (!lower.startsWith("http:") && !lower.startsWith("https:") &&
            !lower.startsWith("about:") && !lower.startsWith("blob:") &&
            !lower.startsWith("data:")) {
            request.action = WebEngineNavigationRequest.IgnoreRequest
        }
    }

    onNewWindowRequested: function(request) {
        if (request && request.requestedUrl) {
            root.url = request.requestedUrl
        }
    }
}
