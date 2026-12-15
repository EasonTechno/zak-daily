package com.zakdaily.app;

import java.io.ByteArrayInputStream;
import java.io.IOException;
import java.nio.charset.StandardCharsets;
import java.util.Base64;

import static com.zakdaily.app.CompletionTransport.*;
import static com.zakdaily.app.CompletionTransportTest.check;

/** Offline transport tests. No credentials, DNS or remote services. */
public final class WebDavTest {
    static Response reply(String method, String raw) throws IOException {
        return response(new ByteArrayInputStream(raw.getBytes(StandardCharsets.UTF_8)), method);
    }

    static void invalid(Runnable action) {
        try {
            action.run();
            throw new AssertionError();
        } catch (IllegalArgumentException expected) {}
    }

    public static void main(String[] args) throws Exception {
        String file = "https://dav.example.org:443/daily/日程.json";
        check(syncEndpoint(file).getRawPath().equals("/daily/%E6%97%A5%E7%A8%8B.json"));
        for (String url : new String[]{
                file + "?query", file + "#hash", file + ".txt", "https://user@dav.example.org/a.json",
                "http://dav.example.org/a.json", "https://dav.example.org:8443/a.json",
                "https://[::1]/a.json", "https://127.0.0.1/a.json", "https://dav.local/a.json",
                "https://dav.example.org/%2e%2e/a.json", "https://dav.example.org/a%0d%0a.json"}) {
            invalid(() -> syncEndpoint(url));
        }
        String auth = Base64.getEncoder().encodeToString("用户:test-only".getBytes(StandardCharsets.UTF_8));
        check(syncHeaders("GET", "用户", "test-only", "").contains("Authorization: Basic " + auth + "\r\n"));
        check(!syncHeaders("GET", "", "", "").contains("Authorization"));
        check(syncHeaders("PUT", "", "", "").endsWith("If-None-Match: *\r\n"));
        check(syncHeaders("PUT", "", "", "\"v1\"").endsWith("If-Match: \"v1\"\r\n"));
        invalid(() -> syncHeaders("DELETE", "", "", ""));
        invalid(() -> syncHeaders("PUT", "bad:name", "invalid", ""));
        invalid(() -> syncHeaders("GET", "", "invalid", ""));
        for (String tag : new String[]{"*", "W/\"weak\"", "\"a\"\r\nX: off", "\"a\",\"b\""}) {
            invalid(() -> syncHeaders("PUT", "", "", tag));
        }

        String prefix = "{\"format\":\"zak-daily-sync\",\"version\":1,\"iterations\":600000,"
                + "\"salt\":\"AAAAAAAAAAAAAAAAAAAAAA==\",\"iv\":\"AAAAAAAAAAAAAAAA\","
                + "\"ciphertext\":\"";
        String body = prefix + "/////////////////////w==\"}";
        check(SyncEnvelope.checked(body).equals(body));
        String reversed = "{\"ciphertext\":\"/////////////////////w==\","
                + "\"format\":\"zak-daily-sync\",\"iterations\":600000,\"iv\":\"AAAAAAAAAAAAAAAA\","
                + "\"salt\":\"AAAAAAAAAAAAAAAAAAAAAA==\",\"version\":1}";
        check(SyncEnvelope.checked(reversed.replace("/", "\\/")).equals(body));
        invalid(() -> SyncEnvelope.checked(body.replace("{", "{\"version\":1,")));
        if (args.length > 0) {
            String sample = java.nio.file.Files.readString(java.nio.file.Path.of(args[0]));
            String canonical = SyncEnvelope.checked(sample);
            check(SyncEnvelope.checked(canonical).equals(canonical));
        }
        invalid(() -> SyncEnvelope.checked("{\"tasks\":[]}"));
        invalid(() -> SyncEnvelope.checked(body + "extra"));
        invalid(() -> SyncEnvelope.checked(body.replace("600000", "1")));
        invalid(() -> SyncEnvelope.checked(body.replace("w==", "x==")));
        invalid(() -> SyncEnvelope.checked(prefix + "AAAAAAAAAAAAAAAAAAAA\"}"));
        String large = prefix + "A".repeat((MAX_SYNC - prefix.length() - 2) / 4 * 4) + "\"}";
        check(SyncEnvelope.checked(large).equals(large));
        invalid(() -> SyncEnvelope.checked(large + "xxxx"));

        String ok = "HTTP/1.1 200 OK\r\n";
        Response read = reply("GET", ok + "ETag: \"v1\"\r\n\r\n" + body);
        check(read.etag.equals("\"v1\"") && read.status == 200 && read.body.equals(body));
        check(reply("GET", ok + "ETag: W/\"weak\"\r\n\r\n" + body).etag.isEmpty());
        for (int code : new int[]{200, 201, 204}) {
            Response put = reply("PUT", "HTTP/1.1 " + code + " OK\r\nETag: \"v2\"\r\n\r\nprivate");
            check(put.status == code && put.body.isEmpty() && put.etag.equals("\"v2\""));
        }
        for (int code : new int[]{302, 307, 401, 404, 412}) {
            try {
                reply("GET", "HTTP/1.1 " + code + " Error\r\n\r\nprivate");
                throw new AssertionError();
            } catch (HttpError expected) {
                check(expected.status == code && expected.getMessage() == null);
            }
        }
        for (String bad : new String[]{"Content-Length: 6291457\r\n\r\n",
                "ETag: \"one\"\r\nETag: \"two\"\r\n\r\n",
                "Transfer-Encoding: chunked\r\n\r\n600001\r\n"}) {
            try {
                reply("GET", ok + bad);
                throw new AssertionError();
            } catch (IOException expected) {}
        }
        System.out.println("Passed WebDAV URL, auth, conditional write, envelope, status and size checks.");
    }
}
