package dev.tansu.notebook;

import android.app.Activity;
import android.content.ActivityNotFoundException;
import android.content.ClipData;
import android.content.ClipboardManager;
import android.content.Intent;
import android.graphics.Color;
import android.net.Uri;
import android.os.Bundle;
import android.view.View;
import android.webkit.JavascriptInterface;
import android.webkit.RenderProcessGoneDetail;
import android.webkit.ValueCallback;
import android.webkit.WebChromeClient;
import android.webkit.WebResourceRequest;
import android.webkit.WebResourceResponse;
import android.webkit.WebSettings;
import android.webkit.WebView;
import android.webkit.WebViewClient;
import android.widget.TextView;
import android.widget.Toast;
import java.io.ByteArrayInputStream;
import java.util.HashMap;
import java.util.Map;
import java.util.concurrent.ExecutorService;
import java.util.concurrent.Executors;
import org.json.JSONObject;

/**
 * One web view showing the app's pages, with calls passed on to the Rust core.
 * Nothing here knows about notebooks.
 */
public final class MainActivity extends Activity {
    /** Never looked up: every request to it is answered below. */
    private static final String HOST = "tansu.invalid";

    private static final String HOME = "https://" + HOST + "/";

    /** One call is always waiting for events, so the number of threads is open. */
    private static final ExecutorService CALLS = Executors.newCachedThreadPool();

    private WebView web;

    /** Waiting for the files chosen for the page's file input. */
    private ValueCallback<Uri[]> picking;

    @Override
    protected void onCreate(Bundle saved) {
        super.onCreate(saved);
        if (!Core.open(this)) {
            TextView sorry = new TextView(this);
            sorry.setPadding(64, 160, 64, 64);
            sorry.setText("Tansu couldn't open its storage. Check that the phone has free space, then start the app again.");
            setContentView(sorry);
            return;
        }
        paint(getPreferences(MODE_PRIVATE).getBoolean("dark", false));
        show();
    }

    private void show() {
        web = new WebView(this);
        WebSettings s = web.getSettings();
        s.setJavaScriptEnabled(true);
        s.setAllowFileAccess(false);
        s.setAllowContentAccess(false);
        s.setTextZoom(100);
        web.setBackgroundColor(Color.TRANSPARENT);
        web.setOverScrollMode(View.OVER_SCROLL_NEVER);
        web.setWebViewClient(new Pages());
        web.setWebChromeClient(new Picker());
        web.addJavascriptInterface(new Calls(), "TansuNative");
        setContentView(web);
        web.loadUrl(HOME);
    }

    /** The bars at the top and bottom take the colour of the page. */
    @SuppressWarnings("deprecation") // the replacement needs Android 11
    private void paint(boolean dark) {
        int paper = Color.parseColor(dark ? "#0B1622" : "#FAF8F3");
        getWindow().setStatusBarColor(paper);
        getWindow().setNavigationBarColor(paper);
        View root = getWindow().getDecorView();
        root.setBackgroundColor(paper);
        root.setSystemUiVisibility(
                dark ? 0 : View.SYSTEM_UI_FLAG_LIGHT_STATUS_BAR | View.SYSTEM_UI_FLAG_LIGHT_NAVIGATION_BAR);
    }

    /** First out of a notebook or window; then out of the app. */
    @Override
    @SuppressWarnings("deprecation")
    public void onBackPressed() {
        if (web == null) {
            super.onBackPressed();
            return;
        }
        web.evaluateJavascript("!!(window.__back && window.__back())", handled -> {
            if (!"true".equals(handled)) moveTaskToBack(true);
        });
    }

    @Override
    protected void onDestroy() {
        if (web != null) web.destroy();
        web = null;
        super.onDestroy();
    }

    /** A web view shows no file chooser unless the app opens one. */
    private final class Picker extends WebChromeClient {
        @Override
        public boolean onShowFileChooser(WebView view, ValueCallback<Uri[]> chosen, FileChooserParams params) {
            if (picking != null) picking.onReceiveValue(null);
            picking = chosen;
            Intent get = new Intent(Intent.ACTION_GET_CONTENT)
                    .addCategory(Intent.CATEGORY_OPENABLE)
                    .setType("*/*")
                    .putExtra(Intent.EXTRA_ALLOW_MULTIPLE, true);
            try {
                startActivityForResult(get, 1);
            } catch (ActivityNotFoundException e) {
                picking.onReceiveValue(null);
                picking = null;
            }
            return true;
        }
    }

    @Override
    protected void onActivityResult(int request, int result, Intent data) {
        if (picking == null) return;
        Uri[] files = null;
        if (result == RESULT_OK && data != null) {
            ClipData many = data.getClipData();
            if (many != null) {
                files = new Uri[many.getItemCount()];
                for (int i = 0; i < files.length; i++) files[i] = many.getItemAt(i).getUri();
            } else if (data.getData() != null) {
                files = new Uri[] {data.getData()};
            }
        }
        picking.onReceiveValue(files);
        picking = null;
    }

    private final class Pages extends WebViewClient {
        @Override
        public WebResourceResponse shouldInterceptRequest(WebView view, WebResourceRequest request) {
            Uri url = request.getUrl();
            if ("blob".equals(url.getScheme()) || "data".equals(url.getScheme())) return null;
            byte[][] file = null;
            if (HOST.equals(url.getHost()) && url.getPath() != null) {
                file = Core.file(Core.bytes(url.getPath().replaceFirst("^/", "")));
            }
            if (file == null) {
                return new WebResourceResponse(
                        "text/plain", "utf-8", 404, "Not Found", null, new ByteArrayInputStream(new byte[0]));
            }
            // "text/html; charset=utf-8" goes in as two separate things.
            String[] type = Core.text(file[1]).split("; charset=");
            Map<String, String> headers = new HashMap<>();
            headers.put("Cache-Control", "no-cache");
            headers.put("Content-Security-Policy", Core.text(file[2]));
            return new WebResourceResponse(
                    type[0],
                    type.length > 1 ? type[1] : null,
                    200,
                    "OK",
                    headers,
                    new ByteArrayInputStream(file[0]));
        }

        /** Only our own pages open here; web links go to the browser. */
        @Override
        public boolean shouldOverrideUrlLoading(WebView view, WebResourceRequest request) {
            Uri url = request.getUrl();
            if (HOST.equals(url.getHost())) return false;
            String scheme = String.valueOf(url.getScheme());
            if (request.hasGesture() && scheme.matches("https?|mailto")) start(new Intent(Intent.ACTION_VIEW, url));
            return true;
        }

        /** Android may stop the page's process to free memory; start a new one. */
        @Override
        public boolean onRenderProcessGone(WebView view, RenderProcessGoneDetail detail) {
            if (view == web) {
                web.destroy();
                show();
            }
            return true;
        }
    }

    private void start(Intent intent) {
        try {
            startActivity(intent);
        } catch (ActivityNotFoundException e) {
            Toast.makeText(this, "No app on this phone opens that kind of file.", Toast.LENGTH_LONG).show();
        }
    }

    /** What the page can ask for (mobile/host/android.js). Runs off the main thread. */
    private final class Calls {
        @JavascriptInterface
        public void call(int id, String cmd, String args) {
            CALLS.execute(() -> {
                String answer = Core.text(Core.call(Core.bytes(cmd), Core.bytes(args)));
                if (answer == null) answer = "{\"err\":\"no answer\"}";
                String js = "__reply(" + id + "," + JSONObject.quote(answer) + ")";
                runOnUiThread(() -> {
                    if (web != null) web.evaluateJavascript(js, null);
                });
            });
        }

        @JavascriptInterface
        public void theme(String name) {
            boolean dark = "dark".equals(name);
            runOnUiThread(() -> {
                getPreferences(MODE_PRIVATE).edit().putBoolean("dark", dark).apply();
                paint(dark);
            });
        }

        @JavascriptInterface
        public void copy(String text) {
            runOnUiThread(() -> getSystemService(ClipboardManager.class)
                    .setPrimaryClip(ClipData.newPlainText("Tansu", text)));
        }

        @JavascriptInterface
        public void open(String rel) {
            Uri uri = VaultFiles.address(rel);
            Intent view = new Intent(Intent.ACTION_VIEW)
                    .setDataAndType(uri, getContentResolver().getType(uri))
                    .addFlags(Intent.FLAG_GRANT_READ_URI_PERMISSION);
            runOnUiThread(() -> start(view));
        }
    }
}
