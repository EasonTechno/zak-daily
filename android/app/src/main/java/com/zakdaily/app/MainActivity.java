package com.zakdaily.app;

import android.annotation.SuppressLint;
import android.app.Activity;
import android.content.ActivityNotFoundException;
import android.content.Intent;
import android.graphics.Insets;
import android.net.Uri;
import android.os.Build;
import android.os.Bundle;
import android.view.WindowInsets;
import android.webkit.JavascriptInterface;
import android.webkit.ValueCallback;
import android.webkit.WebChromeClient;
import android.webkit.WebSettings;
import android.webkit.WebView;
import android.widget.FrameLayout;
import android.widget.Toast;
import android.window.OnBackInvokedDispatcher;

import java.io.IOException;
import java.io.OutputStream;
import java.nio.charset.StandardCharsets;

public final class MainActivity extends Activity {
    private static final int IMPORT = 1;
    private static final int EXPORT = 2;
    private WebView web;
    private ValueCallback<Uri[]> chooser;
    private String pendingExport;

    @Override
    @SuppressLint({"SetJavaScriptEnabled", "AddJavascriptInterface"})
    @SuppressWarnings("deprecation")
    protected void onCreate(Bundle state) {
        super.onCreate(state);
        FrameLayout root = new FrameLayout(this);
        web = new WebView(this);
        root.addView(web);
        if (Build.VERSION.SDK_INT == 26) {
            // API 26 has no theme attribute for dark navigation buttons.
            getWindow().getDecorView().setSystemUiVisibility(
                    android.view.View.SYSTEM_UI_FLAG_LIGHT_STATUS_BAR |
                    android.view.View.SYSTEM_UI_FLAG_LIGHT_NAVIGATION_BAR);
        }
        if (Build.VERSION.SDK_INT >= 30) {
            if (Build.VERSION.SDK_INT < 35) getWindow().setDecorFitsSystemWindows(false);
            root.setOnApplyWindowInsetsListener((view, windowInsets) -> {
                Insets padding = windowInsets.getInsets(WindowInsets.Type.systemBars()
                        | WindowInsets.Type.displayCutout() | WindowInsets.Type.ime());
                view.setPadding(padding.left, padding.top, padding.right, padding.bottom);
                return WindowInsets.CONSUMED;
            });
        }
        setContentView(root);
        if (Build.VERSION.SDK_INT >= 33) {
            getOnBackInvokedDispatcher().registerOnBackInvokedCallback(
                    OnBackInvokedDispatcher.PRIORITY_DEFAULT, this::handleBack);
        }

        WebSettings settings = web.getSettings();
        settings.setDomStorageEnabled(true);
        settings.setJavaScriptEnabled(true);
        settings.setAllowFileAccess(false);
        settings.setAllowContentAccess(false);
        settings.setBlockNetworkLoads(true);
        settings.setMixedContentMode(WebSettings.MIXED_CONTENT_NEVER_ALLOW);
        web.setWebViewClient(new LocalWebClient(getAssets()));
        web.setWebChromeClient(new WebChromeClient() {
            @Override
            public boolean onShowFileChooser(WebView view, ValueCallback<Uri[]> callback,
                                             FileChooserParams params) {
                if (chooser != null || !LocalWebClient.home(view.getUrl())) {
                    callback.onReceiveValue(null);
                    return true;
                }
                chooser = callback;
                // Providers sometimes identify .json files as plain text or binary.
                Intent open = new Intent(Intent.ACTION_OPEN_DOCUMENT)
                        .addCategory(Intent.CATEGORY_OPENABLE)
                        .setType("*/*")
                        .putExtra(Intent.EXTRA_MIME_TYPES, new String[]{
                                "application/json", "text/plain", "application/octet-stream"});
                if (!openPicker(open, IMPORT)) finishImport(null);
                return true;
            }
        });
        web.addJavascriptInterface(new BackupBridge(), "zakAndroid");
        web.loadUrl(LocalWebClient.HOME);
    }

    /** Android 12 and earlier. Android 13+ routes gestures through the dispatcher. */
    @Override
    @SuppressWarnings("deprecation")
    public void onBackPressed() {
        handleBack();
    }

    private void handleBack() {
        web.evaluateJavascript("(function(){" +
                "if(typeof window.zakHandleBack==='function' && window.zakHandleBack()===true)return true;" +
                "var d=document.querySelector('dialog[open]');if(d){d.close();return true;}" +
                "return false;})()", handled -> {
            if (isDestroyed() || "true".equals(handled)) return;
            if (web.canGoBack()) web.goBack();
            else moveTaskToBack(true);
        });
    }

    private boolean openPicker(Intent intent, int requestCode) {
        try {
            startActivityForResult(intent, requestCode);
            return true;
        } catch (ActivityNotFoundException | SecurityException e) {
            message("无法打开系统文件选择器");
            return false;
        }
    }

    public final class BackupBridge {
        @JavascriptInterface
        public void exportJson(String filename, String jsonString) {
            if (jsonString == null) return;
            runOnUiThread(() -> {
                if (isDestroyed() || pendingExport != null || !LocalWebClient.home(web.getUrl())) return;
                String name = (filename == null || !filename.matches("[\\p{L}0-9_. -]{1,110}\\.json"))
                        ? "Zak-Daily.json" : filename;
                pendingExport = jsonString;
                Intent save = new Intent(Intent.ACTION_CREATE_DOCUMENT)
                        .addCategory(Intent.CATEGORY_OPENABLE)
                        .setType("application/json")
                        .putExtra(Intent.EXTRA_TITLE, name);
                if (!openPicker(save, EXPORT)) pendingExport = null;
            });
        }
    }

    private void finishImport(Uri uri) {
        ValueCallback<Uri[]> callback = chooser;
        chooser = null;
        if (callback != null) callback.onReceiveValue(uri == null ? null : new Uri[]{uri});
    }

    @Override
    protected void onActivityResult(int requestCode, int resultCode, Intent data) {
        super.onActivityResult(requestCode, resultCode, data);
        Uri uri = resultCode == RESULT_OK && data != null ? data.getData() : null;
        if (uri != null && !"content".equals(uri.getScheme())) uri = null;
        if (requestCode == IMPORT) {
            finishImport(uri);
        } else if (requestCode == EXPORT) {
            String json = pendingExport;
            pendingExport = null;
            if (uri != null && json != null) writeBackup(uri, json);
            else if (resultCode == RESULT_OK) message("导出中断，请重试");
        }
    }

    private void writeBackup(Uri uri, String json) {
        new Thread(() -> {
            try (OutputStream stream = getContentResolver().openOutputStream(uri, "w")) {
                if (stream == null) throw new IOException("Cannot open document");
                stream.write(json.getBytes(StandardCharsets.UTF_8));
            } catch (IOException | SecurityException e) {
                runOnUiThread(() -> message("导出失败，请重试"));
                return;
            }
            runOnUiThread(() -> message("备份已保存"));
        }, "ZakDaily-Export").start();
    }

    private void message(String text) {
        Toast.makeText(getApplicationContext(), text, Toast.LENGTH_SHORT).show();
    }

    @Override
    protected void onPause() {
        web.onPause();
        super.onPause();
    }

    @Override
    protected void onResume() {
        super.onResume();
        web.onResume();
    }

    @Override
    protected void onDestroy() {
        finishImport(null);
        web.removeJavascriptInterface("zakAndroid");
        ((FrameLayout) web.getParent()).removeView(web);
        web.destroy();
        super.onDestroy();
    }
}
