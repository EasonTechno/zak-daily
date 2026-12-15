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
import java.util.Locale;

import javax.net.ssl.SSLParameters;
import javax.net.ssl.SSLSocket;
import javax.net.ssl.SSLSocketFactory;

/**
 * Single POST, no redirects, cookies, proxies or caching. Connect to the validated DNS result
 * directly while retaining the original hostname for SNI and HTTPS certificate verification.
 */
final class CompletionTransport {
    static final int MAX_REPLY = 768 * 1024;
    private volatile Socket socket;
    private volatile boolean stopped;

    static final class HttpError extends IOException {
        final int status;
        HttpError(int status) { this.status = status; }
    }

    static URI endpoint(String value) {
        URI uri = URI.create(value);
        String host = uri.getHost();
        String path = uri.getRawPath();
        if (value.length() > 1024 || !"https".equalsIgnoreCase(uri.getScheme()) ||
                host == null || host.length() > 253 || !host.matches("[a-zA-Z0-9.-]+[.][a-zA-Z]{2,63}") ||
                host.toLowerCase(Locale.ROOT).matches(".*[.](local|localhost|internal|lan|home|arpa)") ||
                uri.getUserInfo() != null || uri.getRawFragment() != null || uri.getRawQuery() != null ||
                (uri.getPort() != -1 && uri.getPort() != 443) ||
                path == null || !path.matches("(/[a-zA-Z0-9._~-]+)*/chat/completions") ||
                path.contains("/../") || path.contains("/./")) throw new IllegalArgumentException();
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
                    (second == 1 && (third == 0 || (third == 13 && (bytes[3] & 255) == 184)))));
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
                    String headers = "POST " + uri.getRawPath() + " HTTP/1.1\r\nHost: " + host
                            + "\r\nAuthorization: Bearer " + key
                            + "\r\nContent-Type: application/json\r\nAccept: application/json"
                            + "\r\nAccept-Encoding: identity\r\nConnection: close\r\nContent-Length: "
                            + json.length + "\r\n\r\n";
                    OutputStream out = tls.getOutputStream();
                    out.write(headers.getBytes(StandardCharsets.US_ASCII));
                    out.write(json);
                    out.flush();
                    return response(new BufferedInputStream(tls.getInputStream()));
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
        String status = line(in);
        if (!status.matches("HTTP/1[.][01] [0-9]{3}( .*)?")) throw new IOException();
        int code = Integer.parseInt(status.substring(9, 12));
        if (code != 200) throw new HttpError(code);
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
            } else if ("transfer-encoding".equals(name)) {
                if (!"chunked".equalsIgnoreCase(value)) throw new IOException();
                chunked = true;
            }
        }
        if (length > MAX_REPLY || (length >= 0 && chunked)) throw new IOException();
        ByteArrayOutputStream result = new ByteArrayOutputStream();
        byte[] buffer = new byte[8192];
        do {
            if (chunked) {
                String size = line(in).split(";", 2)[0];
                if (!size.matches("[0-9a-fA-F]{1,7}")) throw new IOException();
                length = Integer.parseInt(size, 16);
                if (length == 0) break;
                if (length > MAX_REPLY - result.size()) throw new IOException();
            }
            while (length != 0) {
                int count = in.read(buffer, 0, length < 0 ? buffer.length : Math.min(buffer.length, length));
                if (count == -1 && length < 0) break;
                if (count <= 0 || result.size() + count > MAX_REPLY) throw new IOException();
                result.write(buffer, 0, count);
                if (length > 0) length -= count;
            }
            if (chunked && !line(in).isEmpty()) throw new IOException();
        } while (chunked);
        return result.toString("UTF-8");
    }
}
