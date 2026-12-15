package com.zakdaily.app;

import android.Manifest;
import android.annotation.SuppressLint;
import android.app.Activity;
import android.content.ActivityNotFoundException;
import android.content.Intent;
import android.graphics.Insets;
import android.net.Uri;
import android.os.Build;
import android.os.Bundle;
import android.provider.Settings;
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
    private static final int NOTIFICATIONS = 3;
    private static final int SETTINGS = 4;
    private WebView web;
    private ValueCallback<Uri[]> chooser;
    private String pendingExport;
    private final ChatClient chat = new ChatClient();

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
        web.setImportantForAutofill(android.view.View.IMPORTANT_FOR_AUTOFILL_NO_EXCLUDE_DESCENDANTS);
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
        web.addJavascriptInterface(new AppBridge(), "zakAndroid");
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
                "if(window.ZakAI && typeof window.ZakAI.close==='function' && window.ZakAI.close()===true)return true;" +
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

    private boolean localPage() {
        return !isDestroyed() && !isFinishing() && LocalWebClient.home(web.getUrl());
    }

    public final class AppBridge {
        @JavascriptInterface
        public void aiChat(String request) {
            runOnUiThread(() -> {
                if (!localPage()) return;
                chat.submit(request, (id, text, error) -> runOnUiThread(() -> {
                    if (localPage()) web.evaluateJavascript("window.zakAIResult && window.zakAIResult("
                            + org.json.JSONObject.quote(id) + "," + org.json.JSONObject.quote(text)
                            + "," + org.json.JSONObject.quote(error) + ")", null);
                }));
            });
        }

        @JavascriptInterface
        public boolean remindersAllowed() {
            return ReminderReceiver.allowed(MainActivity.this);
        }

        @JavascriptInterface
        public void requestReminders() {
            runOnUiThread(() -> {
                if (!localPage()) return;
                if (remindersAllowed()) {
                    reportPermission();
                } else if (Build.VERSION.SDK_INT >= 33 && checkSelfPermission(
                        Manifest.permission.POST_NOTIFICATIONS) != android.content.pm.PackageManager.PERMISSION_GRANTED
                        && (!getPreferences(MODE_PRIVATE).getBoolean("asked", false)
                        || shouldShowRequestPermissionRationale(Manifest.permission.POST_NOTIFICATIONS))) {
                    getPreferences(MODE_PRIVATE).edit().putBoolean("asked", true).apply();
                    requestPermissions(new String[]{Manifest.permission.POST_NOTIFICATIONS}, NOTIFICATIONS);
                } else {
                    Intent settings = new Intent(Settings.ACTION_APP_NOTIFICATION_SETTINGS)
                            .putExtra(Settings.EXTRA_APP_PACKAGE, getPackageName());
                    try {
                        startActivityForResult(settings, SETTINGS);
                    } catch (ActivityNotFoundException | SecurityException ignored) {
                        reportPermission();
                    }
                }
            });
        }

        @JavascriptInterface
        public void setReminders(String tasks) {
            if (tasks == null || tasks.length() > 4 * 1024 * 1024) return;
            runOnUiThread(() -> {
                if (localPage()) ReminderReceiver.update(MainActivity.this, tasks);
            });
        }

        @JavascriptInterface
        public void exportJson(String filename, String jsonString) {
            export(filename, jsonString, "json", "application/json");
        }

        @JavascriptInterface
        public void exportIcs(String filename, String ics) {
            export(filename, ics, "ics", "text/calendar");
        }

        private void export(String filename, String content, String extension, String mime) {
            if (content == null) return;
            runOnUiThread(() -> {
                if (pendingExport != null || !localPage()) return;
                String name = (filename == null || !filename.matches("[\\p{L}0-9_. -]{1,110}\\." + extension))
                        ? "Zak-Daily." + extension : filename;
                pendingExport = content;
                Intent save = new Intent(Intent.ACTION_CREATE_DOCUMENT)
                        .addCategory(Intent.CATEGORY_OPENABLE)
                        .setType(mime)
                        .putExtra(Intent.EXTRA_TITLE, name);
                if (!openPicker(save, EXPORT)) pendingExport = null;
            });
        }
    }

    private void reportPermission() {
        ReminderReceiver.update(this, null);
        if (localPage()) web.evaluateJavascript("window.zakRemindersResult && window.zakRemindersResult("
                + ReminderReceiver.allowed(this) + ")", null);
    }

    @Override
    public void onRequestPermissionsResult(int requestCode, String[] permissions, int[] results) {
        super.onRequestPermissionsResult(requestCode, permissions, results);
        if (requestCode == NOTIFICATIONS) reportPermission();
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
        if (requestCode == SETTINGS) {
            reportPermission();
        } else if (requestCode == IMPORT) {
            finishImport(uri);
        } else if (requestCode == EXPORT) {
            String content = pendingExport;
            pendingExport = null;
            if (uri != null && content != null) writeFile(uri, content);
            else if (resultCode == RESULT_OK) message("导出中断，请重试");
        }
    }

    private void writeFile(Uri uri, String content) {
        new Thread(() -> {
            try (OutputStream stream = getContentResolver().openOutputStream(uri, "w")) {
                if (stream == null) throw new IOException("Cannot open document");
                stream.write(content.getBytes(StandardCharsets.UTF_8));
            } catch (IOException | SecurityException e) {
                runOnUiThread(() -> message("导出失败，请重试"));
                return;
            }
            runOnUiThread(() -> message("文件已保存"));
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
        // Also reconcile if notification permissions changed outside the app.
        ReminderReceiver.update(this, null);
    }

    @Override
    protected void onDestroy() {
        chat.close();
        finishImport(null);
        web.removeJavascriptInterface("zakAndroid");
        ((FrameLayout) web.getParent()).removeView(web);
        web.destroy();
        super.onDestroy();
    }
}
