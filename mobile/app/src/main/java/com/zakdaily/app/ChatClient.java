package com.zakdaily.app;

import org.json.JSONArray;
import org.json.JSONException;
import org.json.JSONObject;

import java.io.IOException;
import java.net.URI;
import java.nio.charset.StandardCharsets;
import java.util.concurrent.Executors;
import java.util.concurrent.ScheduledExecutorService;
import java.util.concurrent.ScheduledFuture;
import java.util.concurrent.TimeUnit;
import java.util.concurrent.atomic.AtomicReference;

/** Run the explicitly requested model call without saving credentials or forwarding provider errors. */
final class ChatClient {
    interface Result { void accept(String id, String text, String error); }
    private final ScheduledExecutorService worker = Executors.newScheduledThreadPool(2);
    private final AtomicReference<CompletionTransport> active = new AtomicReference<>();

    void cancel() {
        CompletionTransport current = active.getAndSet(null);
        if (current != null) current.cancel();
    }

    void close() {
        cancel();
        worker.shutdownNow();
    }

    void submit(String request, Result callback) {
        if (request == null || request.length() > 256 * 1024) { callback.accept("", "", "内容过长，请缩短后重试"); return; }
        JSONObject data;
        String id;
        try {
            data = new JSONObject(request);
            id = data.getString("id");
            if (!id.matches("[a-zA-Z0-9_.-]{1,64}")) return;
        } catch (JSONException malformed) {
            return;
        }
        CompletionTransport transport = new CompletionTransport();
        if (!active.compareAndSet(null, transport)) {
            callback.accept(id, "", "正在等待上一条回复，请稍后再试");
            return;
        }
        ScheduledFuture<?> timeout = worker.schedule(() -> {
            if (active.compareAndSet(transport, null)) {
                transport.cancel();
                callback.accept(id, "", "请求超时，请稍后重试");
            }
        }, 60, TimeUnit.SECONDS);
        worker.execute(() -> {
            String text = "", error = "";
            try {
                text = complete(data, transport);
            } catch (CompletionTransport.HttpError failure) {
                int status = failure.status;
                if (status == 401 || status == 403) error = "请检查 API Key 和模型访问权限";
                else if (status == 429) error = "请求过于频繁或额度不足，请稍后重试";
                else error = "模型服务返回 HTTP " + status + "，请检查地址和模型名";
            } catch (IllegalArgumentException invalid) {
                error = "请检查公网 HTTPS 地址、密钥、模型名和消息长度";
            } catch (IOException unavailable) {
                error = "无法连接模型服务，请检查网络、HTTPS 证书与地址";
            } catch (JSONException | RuntimeException | StackOverflowError invalid) {
                error = "无法读取模型回复，请检查服务是否支持 Chat Completions";
            }
            timeout.cancel(false);
            if (active.compareAndSet(transport, null)) callback.accept(id, text, error);
        });
    }

    private String complete(JSONObject data, CompletionTransport transport) throws JSONException, IOException {
        URI endpoint = CompletionTransport.endpoint(data.getString("endpoint"));
        String key = data.getString("key");
        String model = data.getString("model").trim();
        JSONArray messages = data.getJSONArray("messages");
        if (!key.matches("[!-~]{1,4096}") || model.isEmpty() || model.length() > 256 ||
                messages.length() == 0 || messages.length() > 40) throw new IllegalArgumentException();
        JSONArray clean = new JSONArray();
        int count = 0;
        for (int i = 0; i < messages.length(); i++) {
            JSONObject message = messages.getJSONObject(i);
            String role = message.getString("role");
            String content = message.getString("content");
            count += content.length();
            if (count > 65536 || !role.matches("system|user|assistant")) throw new IllegalArgumentException();
            clean.put(new JSONObject().put("role", role).put("content", content));
        }
        byte[] body = new JSONObject().put("model", model).put("messages", clean).put("stream", false)
                .toString().getBytes(StandardCharsets.UTF_8);
        if (body.length > 240 * 1024) throw new IllegalArgumentException();
        String reply = transport.post(endpoint, key, body);
        Object content = new JSONObject(reply).getJSONArray("choices").getJSONObject(0)
                .getJSONObject("message").get("content");
        if (!(content instanceof String)) throw new JSONException("invalid");
        String answer = ((String) content).trim();
        if (answer.isEmpty() || answer.length() > 128000 || answer.contains(key))
            throw new JSONException("invalid");
        return answer;
    }
}
