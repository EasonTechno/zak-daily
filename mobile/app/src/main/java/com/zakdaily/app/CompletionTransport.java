package com.zakdaily.app;

import java.io.BufferedInputStream;
import java.io.ByteArrayOutputStream;
import java.io.EOFException;
import java.io.IOException;
import java.io.InputStream;
import java.io.OutputStream;
import java.net.InetAddress;
import java.net.InetSocketAddress;
import java.net.Proxy;
import java.net.Socket;
import java.net.URI;
import java.nio.charset.StandardCharsets;
import java.util.Base64;
import java.util.Locale;

import javax.net.ssl.SSLParameters;
import javax.net.ssl.SSLSocket;
import javax.net.ssl.SSLSocketFactory;

/**
 * Single HTTPS request for chat or sync. No redirects, cookies, proxies or caching. Connect to the validated DNS result
 * directly while retaining the original hostname for SNI and HTTPS certificate verification.
 */
final class CompletionTransport {
    static final int MAX_REPLY = 768 * 1024;
    static final int MAX_SYNC = 6 * 1024 * 1024;
    private volatile Socket socket;
    private volatile boolean stopped;

    static final class HttpError extends IOException {
        final int status;
        HttpError(int status) { this.status = status; }
    }

    static final class Response {
        final int status;
        final String etag, body;
        Response(int status, String etag, String body) {
            this.status = status;
            this.etag = etag;
            this.body = body;
        }
    }

    static URI endpoint(String value) {
        URI uri = publicEndpoint(value);
        String path = uri.getRawPath();
        if (!path.matches("(/[a-zA-Z0-9._~-]+)*/chat/completions") ||
                path.contains("/../") || path.contains("/./")) throw new IllegalArgumentException();
        return uri;
    }

    static URI syncEndpoint(String value) {
        URI uri = publicEndpoint(value);
        String path = uri.getPath();
        if (!uri.getRawPath().endsWith(".json") || path.contains("//") ||
                path.contains("/../") || path.contains("/./") ||
                value.toLowerCase(Locale.ROOT).matches(".*%(2f|5c).*") ||
                path.chars().anyMatch(c -> c < 32 || c == 127)) throw new IllegalArgumentException();
        String ascii = uri.toASCIIString();
        if (ascii.length() > 1024) throw new IllegalArgumentException();
        return URI.create(ascii);
    }

    private static URI publicEndpoint(String value) {
        URI uri = URI.create(value);
        String host = uri.getHost();
        if (value.length() > 1024 || !"https".equalsIgnoreCase(uri.getScheme()) ||
                host == null || host.length() > 253 || !host.matches("[a-zA-Z0-9.-]+[.][a-zA-Z]{2,63}") ||
                host.toLowerCase(Locale.ROOT).matches(".*[.](local|localhost|localdomain|internal|lan|home|arpa|onion)") ||
                uri.getUserInfo() != null || uri.getRawFragment() != null || uri.getRawQuery() != null ||
                !(uri.getRawAuthority().equals(host) || uri.getRawAuthority().equals(host + ":443")) ||
                uri.getRawPath() == null) throw new IllegalArgumentException();
        return uri;
    }

    static boolean publicAddress(InetAddress ip) {
        if (ip.isAnyLocalAddress() || ip.isLoopbackAddress() || ip.isLinkLocalAddress() ||
                ip.isSiteLocalAddress() || ip.isMulticastAddress()) return false;
        byte[] bytes = ip.getAddress();
        int first = bytes[0] & 255, second = bytes[1] & 255, third = bytes[2] & 255;
        if (bytes.length == 16) {
            // Global IPv6 unicast only. Exclude 6to4, Teredo and documentation ranges.
            return (first & 224) == 32 && !(first == 32 && (second == 2 ||
                    (second == 1 && (third <= 1 || (third == 13 && (bytes[3] & 255) == 184))))) &&
                    !(first == 63 && (second == 254 || (second == 255 && third <= 15)));
        }
        return first > 0 && first < 224 &&
                !(first == 100 && second >= 64 && second <= 127) &&
                !(first == 192 && ((second == 0 && (third == 0 || third == 2)) ||
                        (second == 88 && third == 99))) &&
                !(first == 198 && (second == 18 || second == 19 || (second == 51 && third == 100))) &&
                !(first == 203 && second == 0 && third == 113);
    }

    void cancel() {
        stopped = true;
        Socket active = socket;
        if (active != null) {
            try { active.close(); } catch (IOException ignored) {}
        }
    }

    String post(URI uri, String key, byte[] json) throws IOException {
        return exchange(uri, "POST", "Authorization: Bearer " + key + "\r\n", json).body;
    }

    static boolean strongTag(String tag) {
        return tag != null && tag.matches("\"[!#-~]{1,256}\"");
    }

    static String syncHeaders(String method, String username, String password, String tag) {
        if (username.isEmpty() != password.isEmpty() || username.length() > 512 || password.length() > 4096 ||
                username.contains(":") || username.chars().anyMatch(c -> c < 32 || c == 127) ||
                password.chars().anyMatch(c -> c < 32 || c == 127)) throw new IllegalArgumentException();
        String headers = "Cache-Control: no-store\r\n";
        if (!username.isEmpty()) {
            byte[] raw = (username + ":" + password).getBytes(StandardCharsets.UTF_8);
            headers += "Authorization: Basic " + Base64.getEncoder().encodeToString(raw) + "\r\n";
        }
        if ("GET".equals(method)) return headers;
        if (!"PUT".equals(method)) throw new IllegalArgumentException();
        if (tag.isEmpty()) return headers + "If-None-Match: *\r\n";
        if (!strongTag(tag)) throw new IllegalArgumentException();
        return headers + "If-Match: " + tag + "\r\n";
    }

    Response sync(URI uri, String method, String username, String password, String tag, byte[] json)
            throws IOException {
        String headers = syncHeaders(method, username, password, tag);
        if ("PUT".equals(method) && (json == null || json.length > MAX_SYNC))
            throw new IllegalArgumentException();
        return exchange(uri, method, headers, "PUT".equals(method) ? json : null);
    }

    private Response exchange(URI uri, String method, String fields, byte[] json) throws IOException {
        String host = uri.getHost();
        InetAddress[] addresses = InetAddress.getAllByName(host);
        for (InetAddress address : addresses) {
            if (!publicAddress(address)) throw new IllegalArgumentException();
        }
        for (InetAddress address : addresses) {
            try (Socket raw = new Socket(Proxy.NO_PROXY)) {
                socket = raw;
                if (stopped) throw new IOException();
                try {
                    raw.connect(new InetSocketAddress(address, 443), 12000);
                } catch (IOException unavailable) {
                    if (stopped) throw unavailable;
                    continue; // Retry DNS alternatives before sending any data.
                }
                SSLSocketFactory factory = (SSLSocketFactory) SSLSocketFactory.getDefault();
                try (SSLSocket tls = (SSLSocket) factory.createSocket(raw, host, 443, true)) {
                    tls.setSoTimeout(55000);
                    SSLParameters parameters = tls.getSSLParameters();
                    parameters.setEndpointIdentificationAlgorithm("HTTPS");
                    tls.setSSLParameters(parameters);
                    tls.startHandshake();
                    String headers = method + " " + uri.getRawPath() + " HTTP/1.1\r\nHost: " + host
                            + "\r\n" + fields + "Accept: application/json\r\n"
                            + "Accept-Encoding: identity\r\nConnection: close\r\n"
                            + (json == null ? "" : "Content-Type: application/json\r\nContent-Length: "
                            + json.length + "\r\n") + "\r\n";
                    OutputStream out = tls.getOutputStream();
                    out.write(headers.getBytes(StandardCharsets.US_ASCII));
                    if (json != null) out.write(json);
                    out.flush();
                    return response(new BufferedInputStream(tls.getInputStream()), method);
                }
            }
        }
        throw new IOException();
    }

    private static String line(InputStream in) throws IOException {
        StringBuilder s = new StringBuilder();
        while (s.length() <= 8192) {
            int b = in.read();
            if (b < 0) throw new EOFException();
            if (b == '\r' && in.read() == '\n') return s.toString();
            if (b < 32 && b != '\t') throw new IOException();
            s.append((char)b);
        }
        throw new IOException();
    }

    static String response(InputStream in) throws IOException {
        return response(in, "POST").body;
    }

    static Response response(InputStream in, String method) throws IOException {
        int limit = "POST".equals(method) ? MAX_REPLY : MAX_SYNC;
        boolean put = "PUT".equals(method);
        String status = line(in);
        if (!status.matches("HTTP/1[.][01] [0-9]{3}( .*)?")) throw new IOException();
        int code = Integer.parseInt(status.substring(9, 12));
        if (code != 200 && !(put && (code == 201 || code == 204))) throw new HttpError(code);
        String tag = null;
        int length = -1, headerSize = 0;
        boolean chunked = false;
        for (String s = line(in); !s.isEmpty(); s = line(in)) {
            headerSize += s.length();
            int colon = s.indexOf(':');
            if (headerSize > 32768 || colon < 1) throw new IOException();
            String name = s.substring(0, colon).toLowerCase(Locale.ROOT);
            String value = s.substring(colon + 1).trim();
            if ("content-length".equals(name)) {
                if (length >= 0 || !value.matches("[0-9]{1,8}")) throw new IOException();
                length = Integer.parseInt(value);
            } else if ("etag".equals(name) && !"POST".equals(method)) {
                if (tag != null) throw new IOException();
                tag = strongTag(value) ? value : "";
            } else if ("transfer-encoding".equals(name)) {
                if (chunked || !"chunked".equalsIgnoreCase(value)) throw new IOException();
                chunked = true;
            }
        }
        if (tag == null) tag = "";
        if (put) return new Response(code, tag, "");
        if (length > limit || (length >= 0 && chunked)) throw new IOException();
        ByteArrayOutputStream result = new ByteArrayOutputStream();
        byte[] buffer = new byte[8192];
        do {
            if (chunked) {
                String size = line(in).split(";", 2)[0];
                if (!size.matches("[0-9a-fA-F]{1,7}")) throw new IOException();
                length = Integer.parseInt(size, 16);
                if (length == 0) break;
                if (length > limit - result.size()) throw new IOException();
            }
            while (length != 0) {
                int count = in.read(buffer, 0, length < 0 ? buffer.length : Math.min(buffer.length, length));
                if (count == -1 && length < 0) break;
                if (count <= 0 || result.size() + count > limit) throw new IOException();
                result.write(buffer, 0, count);
                if (length > 0) length -= count;
            }
            if (chunked && !line(in).isEmpty()) throw new IOException();
        } while (chunked);
        return new Response(code, tag, result.toString("UTF-8"));
    }
}
