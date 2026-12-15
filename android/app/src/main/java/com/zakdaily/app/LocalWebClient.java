package com.zakdaily.app;

import android.content.ActivityNotFoundException;
import android.content.Intent;
import android.content.res.AssetManager;
import android.net.Uri;
import android.webkit.WebResourceRequest;
import android.webkit.WebResourceResponse;
import android.webkit.WebView;
import android.webkit.WebViewClient;

import java.io.IOException;
import java.io.InputStream;
import java.util.Collections;

/** A stable HTTPS origin for localStorage. Every resource comes from the APK. */
final class LocalWebClient extends WebViewClient {
    private static final String HOST = "appassets.androidplatform.net";
    static final String HOME = "https://" + HOST + "/index.html";
    private final AssetManager assets;

    LocalWebClient(AssetManager assets) {
        this.assets = assets;
    }

    private static boolean local(Uri uri) {
        return "https".equals(uri.getScheme()) && HOST.equals(uri.getAuthority());
    }

    static boolean home(String url) {
        if (url == null) return false;
        Uri uri = Uri.parse(url);
        return local(uri) && "/index.html".equals(uri.getPath());
    }

    @Override
    public boolean shouldOverrideUrlLoading(WebView view, WebResourceRequest request) {
        if (!request.isForMainFrame()) return true;
        Uri uri = request.getUrl();
        if (local(uri)) return !home(uri.toString());

        // Never load another site's scripts into a WebView with a native bridge.
        if (request.hasGesture() && uri.getHost() != null &&
                ("https".equals(uri.getScheme()) || "http".equals(uri.getScheme()))) {
            try {
                view.getContext().startActivity(new Intent(Intent.ACTION_VIEW, uri)
                        .addCategory(Intent.CATEGORY_BROWSABLE));
            } catch (ActivityNotFoundException | SecurityException ignored) {
                // Keep the current screen when no browser is available.
            }
        }
        return true;
    }

    @Override
    public WebResourceResponse shouldInterceptRequest(WebView view, WebResourceRequest request) {
        Uri uri = request.getUrl();
        String path = uri.getPath();
        if (!local(uri) || !"GET".equals(request.getMethod()) || path == null ||
                !path.matches("/[a-zA-Z0-9_./-]+") || path.contains("..") ||
                (request.isForMainFrame() && !home(uri.toString()))) {
            return missing();
        }
        try {
            InputStream file = assets.open(path.substring(1));
            String type = mimeType(path);
            String encoding = type.startsWith("image/") ? null : "UTF-8";
            return new WebResourceResponse(type, encoding, 200, "OK",
                    Collections.singletonMap("Content-Security-Policy",
                            "default-src 'self'; style-src 'self' 'unsafe-inline'; img-src 'self' data:; " +
                            "frame-src 'none'; object-src 'none'; base-uri 'none'; form-action 'none'; " +
                            "worker-src 'none'; connect-src 'none'"), file);
        } catch (IOException e) {
            return missing();
        }
    }

    private static WebResourceResponse missing() {
        return new WebResourceResponse("text/plain", "UTF-8", 404, "Not Found",
                Collections.emptyMap(), null);
    }

    private static String mimeType(String path) {
        if (path.endsWith(".html")) return "text/html";
        if (path.endsWith(".js") || path.endsWith(".mjs")) return "text/javascript";
        if (path.endsWith(".css")) return "text/css";
        if (path.endsWith(".png")) return "image/png";
        if (path.endsWith(".svg")) return "image/svg+xml";
        if (path.endsWith(".webmanifest")) return "application/manifest+json";
        if (path.endsWith(".json")) return "application/json";
        if (path.endsWith(".woff2")) return "font/woff2";
        return "application/octet-stream";
    }
}
