package com.zakdaily.app;

import java.io.ByteArrayInputStream;
import java.io.IOException;
import java.net.InetAddress;
import java.nio.charset.StandardCharsets;

/** Offline JVM smoke tests. No network calls or credentials. */
public final class CompletionTransportTest {
    static void check(boolean ok) {
        if (!ok) throw new AssertionError();
    }

    static String response(String raw) throws IOException {
        return CompletionTransport.response(new ByteArrayInputStream(raw.getBytes(StandardCharsets.UTF_8)));
    }

    public static void main(String[] args) throws Exception {
        String example = "https://provider.example/v1/chat/completions";
        check(CompletionTransport.endpoint(example).getHost().equals("provider.example"));
        for (String value : new String[]{
                example + "?user=x", example + "#fragment", example + "/extra",
                "http://provider.example/chat/completions", "https://localhost/chat/completions",
                "https://provider.local/chat/completions", "https://user@provider.example/chat/completions",
                "https://provider.example:8080/chat/completions", "https://127.0.0.1/chat/completions",
                "https://provider.example/../../chat/completions", "https://[::1]/chat/completions"}) {
            try {
                CompletionTransport.endpoint(value);
                throw new AssertionError(value);
            } catch (IllegalArgumentException expected) {}
        }
        for (String value : new String[]{"127.0.0.1", "0.0.0.0", "169.254.1.1", "10.0.0.3",
                "100.64.0.1", "192.168.0.1", "172.16.0.1", "224.0.0.1", "255.255.255.255",
                "::", "::1", "fc00::1", "fe80::1", "::ffff:10.0.0.1", "2002:c0a8::1", "2001:db8::1", "2001:1ff::1", "3ffe::1", "3fff:f::1"}) {
            check(!CompletionTransport.publicAddress(InetAddress.getByName(value)));
        }
        check(CompletionTransport.publicAddress(InetAddress.getByName("8.8.8.8")));
        check(CompletionTransport.publicAddress(InetAddress.getByName("2606:4700:4700::1111")));
        String ok = "HTTP/1.1 200 OK\r\n";
        String chunked = ok + "Transfer-Encoding: chunked\r\n\r\n";
        check(response(chunked + "3\r\n任\r\n3;extra=1\r\n务\r\n0\r\n\r\n").equals("任务"));
        check(response(ok + "Content-Length: 6\r\n\r\n任务").equals("任务"));
        check(response(ok + "Connection: close\r\n\r\n{}").equals("{}"));
        for (String value : new String[]{"HTTP/1.1 302 Found\r\nLocation: https://provider.example/\r\n\r\n",
                ok + "Content-Length: 786433\r\n\r\n", ok + "Content-Length: 4\r\n\r\n12",
                chunked + "C0001\r\n", chunked + "x\r\n", ok + "invalid\r\n\r\n",
                ok + "Content-Length: 2\r\nTransfer-Encoding: chunked\r\n\r\n0\r\n\r\n"}) {
            try {
                response(value);
                throw new AssertionError(value);
            } catch (IOException expected) {}
        }
        System.out.println("Passed endpoint, IP address, redirect, UTF-8, framing and size checks.");
    }
}
