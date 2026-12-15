//! Desktop's synchronous HTTPS boundary. Call these functions off the UI thread.
//! The system curl reads a single request from stdin. No shell, temporary files,
//! redirects, user curlrc files, or credentials in the command line.

use base64::{engine::general_purpose::STANDARD, Engine};
use serde_json::{json, Value};
use std::io::{Read, Write};
use std::process::{Command, Stdio};

const DAV_LIMIT: usize = 6 * 1024 * 1024;
const CHAT_LIMIT: usize = 768 * 1024;
const HEADER_LIMIT: usize = 32 * 1024;
const URL_ERROR: &str = "请使用公网 HTTPS 地址，不含账号、参数或片段。";
const NETWORK_ERROR: &str = "无法连接服务，请检查网络、地址和 HTTPS 证书。";
const BAD_RESPONSE: &str = "服务返回了无效响应。";
const TOO_LARGE: &str = "响应内容过大，请缩小数据范围后重试。";
const STALE: &str = "云端文件已变化，请重新预览后再同步。";
const INVALID_ETAG: &str = "需要服务器提供强 ETag，未写入云端。";
const INVALID_FILE: &str = "文件不符合 Zak Daily 加密格式。";

type Result<T> = std::result::Result<T, String>;

#[cfg(target_os = "windows")]
fn system_curl() -> Result<Command> {
    use std::os::windows::process::CommandExt;
    // Use the OS installation, independent of PATH and the launch directory.
    let root = std::env::var_os("SystemRoot").ok_or("无法定位 Windows 系统目录。")?;
    let dir = std::path::PathBuf::from(root);
    if !dir.is_absolute() || dir.to_string_lossy().starts_with(['\\', '/']) {
        return Err("无效的 Windows 系统目录。".into());
    }
    let mut command = Command::new(dir.join(r"System32\curl.exe"));
    command.creation_flags(0x0800_0000); // CREATE_NO_WINDOW
    Ok(command)
}

#[cfg(not(target_os = "windows"))]
fn system_curl() -> Result<Command> {
    Ok(Command::new("/usr/bin/curl"))
}

fn curl_command(limit: usize) -> Result<Command> {
    let mut command = system_curl()?;
    // -q must be the very first argument. Keep normal proxy configuration, but
    // never print diagnostics or write TLS session secrets to a key log.
    command
        .args([
            "-q",
            "--silent",
            "--globoff",
            "--proto",
            "=https",
            "--proto-redir",
            "=https",
            "--max-redirs",
            "0",
            "--connect-timeout",
            "12",
            "--max-time",
            "60",
            "--suppress-connect-headers",
            "--include",
            "--max-filesize",
        ])
        .arg(limit.to_string())
        .args(["--config", "-"])
        .env_remove("SSLKEYLOGFILE")
        .env_remove("CURL_TRACE");
    Ok(command)
}

fn run_curl(config: &str, limit: usize) -> Result<Vec<u8>> {
    let mut command = curl_command(limit)?;
    run_process(&mut command, config.as_bytes(), limit + HEADER_LIMIT)
}

fn run_process(command: &mut Command, input: &[u8], max_bytes: usize) -> Result<Vec<u8>> {
    let mut child = command
        .stdin(Stdio::piped())
        .stdout(Stdio::piped())
        .stderr(Stdio::null())
        .spawn()
        .map_err(|_| "无法启动系统 curl，请检查系统组件。")?;
    let mut bytes = Vec::new();
    // curl reads the full config (including the JSON body) before it transfers.
    // Closing stdin signals EOF. Bound reads independently of Content-Length,
    // including for chunked responses and older curl versions.
    let transfer = (|| -> Result<()> {
        child
            .stdin
            .take()
            .ok_or(NETWORK_ERROR)?
            .write_all(input)
            .map_err(|_| NETWORK_ERROR)?;
        child
            .stdout
            .take()
            .ok_or(NETWORK_ERROR)?
            .take((max_bytes + 1) as u64)
            .read_to_end(&mut bytes)
            .map_err(|_| NETWORK_ERROR)?;
        if bytes.len() > max_bytes {
            return Err(TOO_LARGE.into());
        }
        Ok(())
    })();
    if transfer.is_err() {
        let _ = child.kill();
    }
    let exit = child.wait().map_err(|_| NETWORK_ERROR)?;
    transfer?;
    match exit.code() {
        Some(0) => Ok(bytes),
        Some(28) => Err("请求超时，请检查网络。同步写入超时后请重新预览。".into()),
        Some(63) => Err(TOO_LARGE.into()),
        _ => Err(NETWORK_ERROR.into()),
    }
}

// A DNS host and explicit resource only. Never let curl reinterpret URL
// credentials, path traversal, a glob, or a second option as a destination.
fn url_ok(url: &str, chat: bool) -> bool {
    if url.len() > 1024
        || url.chars().any(|c| {
            c.is_control()
                || c.is_whitespace()
                || matches!(c, '?' | '#' | '@' | '\\' | '"' | '{' | '}' | '[' | ']')
        })
    {
        return false;
    }
    let Some((authority, path)) = url.strip_prefix("https://").and_then(|s| s.split_once('/'))
    else {
        return false;
    };
    let host = authority.strip_suffix(":443").unwrap_or(authority);
    if host.len() > 253
        || !host.contains('.')
        || !host.split('.').all(|label| {
            !label.is_empty()
                && label.len() <= 63
                && !label.starts_with('-')
                && !label.ends_with('-')
                && label
                    .bytes()
                    .all(|b| b.is_ascii_alphanumeric() || b == b'-')
        })
    {
        return false;
    }
    let tld = host
        .rsplit('.')
        .next()
        .unwrap_or_default()
        .to_ascii_lowercase();
    if tld.len() < 2
        || !tld.bytes().all(|b| b.is_ascii_alphabetic())
        || matches!(
            tld.as_str(),
            "localhost" | "local" | "localdomain" | "internal" | "lan" | "home" | "arpa" | "onion"
        )
    {
        return false;
    }
    if chat {
        if !url.ends_with("/chat/completions") {
            return false;
        }
    } else if !path.ends_with(".json") {
        return false;
    }
    path.split('/').all(valid_segment)
}

fn valid_segment(part: &str) -> bool {
    if part.is_empty() {
        return false;
    }
    let mut bytes = part.bytes();
    let mut decoded = Vec::with_capacity(part.len());
    while let Some(b) = bytes.next() {
        if b == b'%' {
            let digit = |byte: u8| char::from(byte).to_digit(16);
            let (Some(a), Some(b)) = (bytes.next().and_then(digit), bytes.next().and_then(digit))
            else {
                return false;
            };
            decoded.push((a * 16 + b) as u8);
        } else {
            decoded.push(b);
        }
    }
    std::str::from_utf8(&decoded).is_ok_and(|s| {
        s != "." && s != ".." && !s.chars().any(|c| c.is_control() || c == '/' || c == '\\')
    })
}

fn strong_etag(tag: &str) -> bool {
    tag.strip_prefix('"')
        .and_then(|s| s.strip_suffix('"'))
        .is_some_and(|v| {
            (1..=256).contains(&v.len()) && v.bytes().all(|b| b.is_ascii_graphic() && b != b'"')
        })
}

fn valid_envelope(value: &Value) -> bool {
    let decoded = |name: &str| STANDARD.decode(value.get(name)?.as_str()?).ok();
    value.as_object().is_some_and(|o| o.len() == 6)
        && value["format"] == "zak-daily-sync"
        && value["version"] == 1
        && value["iterations"] == 600000
        && decoded("salt").is_some_and(|s| s.len() == 16)
        && decoded("iv").is_some_and(|v| v.len() == 12)
        && decoded("ciphertext").is_some_and(|v| v.len() >= 16)
}

// Curl config values are fully quoted. JSON escapes control characters itself;
// we still reject raw control bytes in all line-oriented config fields.
fn option(config: &mut String, name: &str, value: &str) -> Result<()> {
    if value.chars().any(char::is_control) {
        return Err("请求参数含非法字符。".into());
    }
    config.push_str(name);
    config.push_str(" = \"");
    for c in value.chars() {
        if c == '"' || c == '\\' {
            config.push('\\');
        }
        config.push(c);
    }
    config.push_str("\"\n");
    Ok(())
}

fn config(method: &str, url: &str) -> Result<String> {
    let chat = method == "POST";
    if !url_ok(url, chat) {
        return Err(format!(
            "{URL_ERROR}{}",
            if chat {
                "AI 接口需以 /chat/completions 结尾。"
            } else {
                "WebDAV 文件名需以 .json 结尾。"
            }
        ));
    }
    let mut out = String::new();
    option(&mut out, "url", url)?;
    option(&mut out, "request", method)?;
    option(&mut out, "header", "Accept: application/json")?;
    option(&mut out, "header", "Cache-Control: no-store")?;
    option(&mut out, "header", "Accept-Encoding: identity")?;
    if method != "GET" {
        option(&mut out, "header", "Content-Type: application/json")?;
        option(&mut out, "header", "Expect:")?;
    }
    Ok(out)
}

fn webdav_config(method: &str, url: &str, user: &str, password: &str) -> Result<String> {
    let mut config = config(method, url)?;
    if user.is_empty() != password.is_empty()
        || user.contains(':')
        || user.len() > 512
        || password.len() > 4096
        || user.chars().chain(password.chars()).any(char::is_control)
    {
        return Err("请同时填写有效的 WebDAV 账号和应用密码，或同时留空。".into());
    }
    if !user.is_empty() {
        let encoded = STANDARD.encode(format!("{user}:{password}"));
        option(
            &mut config,
            "header",
            &format!("Authorization: Basic {encoded}"),
        )?;
    }
    Ok(config)
}

struct Response<'a> {
    status: u16,
    etag: Option<String>,
    body: &'a [u8],
}

fn parse_response(bytes: &[u8], limit: usize) -> Result<Response<'_>> {
    // --include places each informational response before the final headers.
    // Never search the payload for a status line or an ETag.
    let mut cursor = 0;
    let mut line = || -> Result<&[u8]> {
        let remaining = &bytes[cursor..bytes.len().min(HEADER_LIMIT)];
        let n = remaining
            .iter()
            .position(|&b| b == b'\n')
            .ok_or(BAD_RESPONSE)?;
        cursor += n + 1;
        let slice = &remaining[..n];
        Ok(slice.strip_suffix(b"\r").unwrap_or(slice))
    };
    let (status, etag) = loop {
        let mut words = std::str::from_utf8(line()?)
            .map_err(|_| BAD_RESPONSE)?
            .split_ascii_whitespace();
        if !matches!(
            words.next(),
            Some("HTTP/1.0" | "HTTP/1.1" | "HTTP/2" | "HTTP/3")
        ) {
            return Err(BAD_RESPONSE.into());
        }
        let status = words
            .next()
            .filter(|s| s.len() == 3)
            .and_then(|s| s.parse::<u16>().ok())
            .ok_or(BAD_RESPONSE)?;
        let mut etag = None;
        loop {
            let header = line()?;
            if header.is_empty() {
                break;
            }
            if header[0].is_ascii_whitespace() {
                return Err(BAD_RESPONSE.into());
            }
            let colon = header.iter().position(|&b| b == b':').ok_or(BAD_RESPONSE)?;
            if header[..colon].eq_ignore_ascii_case(b"etag") {
                if etag.is_some() {
                    return Err(BAD_RESPONSE.into());
                }
                let tag = std::str::from_utf8(&header[colon + 1..]).map_err(|_| INVALID_ETAG)?;
                etag = Some(tag.trim_matches([' ', '\t']).to_owned());
            }
        }
        if !(100..200).contains(&status) || status == 101 {
            break (status, etag);
        }
    };
    let body = &bytes[cursor..];
    if body.len() > limit {
        return Err(TOO_LARGE.into());
    }
    Ok(Response { status, etag, body })
}

fn error(status: u16) -> String {
    match status {
        300..=399 => "不允许重定向，请使用最终 HTTPS 地址。".into(),
        401 | 403 => "服务拒绝访问，请核对凭据和权限。".into(),
        409 | 412 => STALE.into(),
        429 => "请求过于频繁或额度不足，请稍后重试。".into(),
        _ => format!("请求失败（HTTP {status}），请检查地址和服务设置。"),
    }
}

// The production transport always invokes the fixed system executable.
// Tests supply an in-memory curl stand-in and verify its stdin and wire output.
type Runner = fn(&str, usize) -> Result<Vec<u8>>;

pub fn chat(url: &str, key: &str, model: &str, messages: &Value) -> Result<String> {
    chat_with(run_curl, url, key, model, messages)
}

fn chat_with(run: Runner, url: &str, key: &str, model: &str, messages: &Value) -> Result<String> {
    let mut request = config("POST", url)?;
    if key.is_empty()
        || key.len() > 4096
        || !key.bytes().all(|b| b.is_ascii_graphic())
        || model.trim().is_empty()
        || model.len() > 256
        || model.chars().any(char::is_control)
    {
        return Err("请填写有效的 API 密钥和模型名称。".into());
    }
    if !messages.as_array().is_some_and(|m| !m.is_empty()) {
        return Err("请先输入对话内容。".into());
    }
    let body = json!({"model":model,"messages":messages,"stream":false}).to_string();
    if body.len() > CHAT_LIMIT {
        return Err("对话内容过长，请减少输入内容。".into());
    }
    option(
        &mut request,
        "header",
        &format!("Authorization: Bearer {key}"),
    )?;
    option(&mut request, "data-binary", &body)?;
    let bytes = run(&request, CHAT_LIMIT)?;
    let res = parse_response(&bytes, CHAT_LIMIT)?;
    if res.status != 200 {
        return Err(error(res.status));
    }
    let answer: Value = serde_json::from_slice(res.body).map_err(|_| BAD_RESPONSE)?;
    let text = answer
        .pointer("/choices/0/message/content")
        .and_then(Value::as_str)
        .filter(|s| !s.trim().is_empty() && !s.contains(key) && s.chars().count() <= 128000)
        .ok_or("未收到有效的 AI 回复，请检查模型设置。")?;
    Ok(text.to_owned())
}

pub fn get(url: &str, user: &str, password: &str) -> Result<Option<(Value, String)>> {
    get_with(run_curl, url, user, password)
}

fn get_with(run: Runner, url: &str, user: &str, password: &str) -> Result<Option<(Value, String)>> {
    let request = webdav_config("GET", url, user, password)?;
    let bytes = run(&request, DAV_LIMIT)?;
    let res = parse_response(&bytes, DAV_LIMIT)?;
    match res.status {
        404 => Ok(None),
        200 => {
            let etag = res.etag.filter(|s| strong_etag(s)).ok_or(INVALID_ETAG)?;
            let envelope: Value = serde_json::from_slice(res.body).map_err(|_| INVALID_FILE)?;
            if !valid_envelope(&envelope) {
                return Err(INVALID_FILE.into());
            }
            Ok(Some((envelope, etag)))
        }
        status => Err(error(status)),
    }
}

pub fn put(
    url: &str,
    user: &str,
    password: &str,
    etag: Option<&str>,
    envelope: &Value,
) -> Result<()> {
    put_with(run_curl, url, user, password, etag, envelope)
}

fn put_with(
    run: Runner,
    url: &str,
    user: &str,
    password: &str,
    etag: Option<&str>,
    envelope: &Value,
) -> Result<()> {
    let mut request = webdav_config("PUT", url, user, password)?;
    match etag {
        Some(tag) if strong_etag(tag) => {
            option(&mut request, "header", &format!("If-Match: {tag}"))?
        }
        None => option(&mut request, "header", "If-None-Match: *")?,
        _ => return Err(INVALID_ETAG.into()),
    }
    let body = envelope.to_string();
    if body.len() > DAV_LIMIT {
        return Err("加密文件超过 6 MiB，无法同步。".into());
    }
    if !valid_envelope(envelope) {
        return Err(INVALID_FILE.into());
    }
    option(&mut request, "data-binary", &body)?;
    let bytes = run(&request, HEADER_LIMIT)?;
    let res = parse_response(&bytes, HEADER_LIMIT)?;
    match res.status {
        200 | 201 | 204 => Ok(()),
        status => Err(error(status)),
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    const CHAT: &str = "https://chat.example.org/v1/chat/completions";
    const DAV: &str = "https://sync.example.org/dav/日历.json";
    const KEY: &str = "sk-unit-test";
    fn envelope() -> Value {
        json!({
            "format":"zak-daily-sync", "version":1, "iterations":600000,
            "salt":STANDARD.encode([3;16]), "iv":STANDARD.encode([5;12]),
            "ciphertext":STANDARD.encode([7;24]),
        })
    }
    fn never_send(_: &str, _: usize) -> Result<Vec<u8>> {
        panic!("invalid request reached transport")
    }

    #[test]
    fn require_explicit_https_resources() {
        assert!(url_ok(CHAT, true));
        assert!(url_ok(DAV, false));
        assert!(url_ok(
            "https://sync.example.org:443/dav/My%20Calendar.json",
            false
        ));
        for url in [
            "http://a.example/a.json",
            "https://x@y.example/a.json",
            "https://a:b@c.example/a.json",
            "https://a.example/a.json?key=abc",
            "https://a.example/#abc.json",
            "https://a.example:80/a.json",
            "https://127.0.0.1/a.json",
            "https://router.local/a.json",
            "https://a.example/%2e./data.json",
            "https://a.example/one%2ftwo.json",
            "https://a.example/\r\nurl=hidden.json",
            "https://a.example/\"hidden.json",
            "https://a.example/{a,b}.json",
            "https://a.example/dir/",
            "https://a.example/%0aabc.json",
            "https://a.example\\@b.example/file.json",
        ] {
            assert!(get_with(never_send, url, "", "").is_err(), "{url}");
        }
        assert!(chat_with(never_send, DAV, KEY, "model", &json!([{}])).is_err());
        assert!(chat_with(never_send, CHAT, "key\nurl = evil", "model", &json!([{}])).is_err());
        assert!(get_with(never_send, DAV, "u:x", "test").is_err());
        assert!(get_with(never_send, DAV, "u", "").is_err());
    }

    #[test]
    fn credential_free_argv_and_quoted_chat_config() {
        let command = curl_command(CHAT_LIMIT).unwrap();
        let args: Vec<_> = command.get_args().map(|a| a.to_str().unwrap()).collect();
        assert_eq!(args[0], "-q");
        assert_eq!(&args[args.len() - 2..], ["--config", "-"]);
        assert!(!args.iter().any(|s| s.contains(KEY)
            || s.contains(CHAT)
            || *s == "--insecure"
            || *s == "--location"));
        assert!(args.windows(2).any(|pair| pair == ["--proto", "=https"]));
        assert!(args.windows(2).any(|pair| pair == ["--max-time", "60"]));
        let prompt = "整理 \"报价\"\\清单\nurl = \"https://not-a-request.example\"";
        let messages = json!([{"role":"user","content":prompt}]);
        let answer=chat_with(|request,limit|{
            assert_eq!(limit,CHAT_LIMIT);
            assert_eq!(request.lines().filter(|line|line.starts_with("url = ")).count(),1);
            assert!(request.contains("request = \"POST\""));
            assert!(request.contains("header = \"Authorization: Bearer sk-unit-test\""));
            let data=request.lines().find_map(|line|line.strip_prefix("data-binary = ")).unwrap();
            let body:String=serde_json::from_str(data).unwrap();
            let body:Value=serde_json::from_str(&body).unwrap();
            assert_eq!(body["stream"],false);
            assert!(body["messages"][0]["content"].as_str().unwrap().contains("\nurl = "));
            Ok("HTTP/2 200 \r\n\r\n{\"choices\":[{\"message\":{\"content\":\" 安排完成。 \"}}]}".as_bytes().to_vec())
        },CHAT,KEY,"model",&messages).unwrap();
        assert_eq!(answer, " 安排完成。 ");
    }

    #[test]
    fn failures_never_relay_provider_text_or_credentials() {
        for mock in [
            (|_: &str, _| Ok(format!("HTTP/1.1 401 Unauthorized\r\n\r\n{KEY}").into_bytes()))
                as Runner,
            |_, _| {
                Ok(
                    format!("HTTP/1.1 307 Temporary Redirect\r\nLocation: {KEY}\r\n\r\n")
                        .into_bytes(),
                )
            },
            |_, _| {
                Ok(format!(
                    "HTTP/2 200\r\n\r\n{{\"choices\":[{{\"message\":{{\"content\":\"{KEY}\"}}}}]}}"
                )
                .into_bytes())
            },
            |_, _| Ok(b"HTTP/2 200\r\n\r\n{}".to_vec()),
        ] {
            let err = chat_with(mock, CHAT, KEY, "m", &json!([{}])).unwrap_err();
            assert!(!err.contains(KEY));
        }
    }

    #[test]
    fn webdav_get_uses_only_the_final_etag() {
        let (value,tag)=get_with(|request,limit|{
            assert_eq!(limit,DAV_LIMIT);
            assert!(request.contains("request = \"GET\""));
            let auth=STANDARD.encode("用户:app:password");
            assert!(request.contains(&format!("Authorization: Basic {auth}")));
            Ok(format!("HTTP/1.1 103 Early Hints\r\nETag: \"old\"\r\n\r\nHTTP/2 200 \r\neTaG: \"current\"\r\n\r\n{}",envelope()).into_bytes())
        },DAV,"用户","app:password").unwrap().unwrap();
        assert_eq!(value, envelope());
        assert_eq!(tag, "\"current\"");
        assert!(get_with(
            |_, _| Ok(b"HTTP/1.1 404 Not Found\r\n\r\n".to_vec()),
            DAV,
            "",
            ""
        )
        .unwrap()
        .is_none());
        for mock in [
            (|_: &str, _| Ok(format!("HTTP/2 200\r\n\r\n{}", envelope()).into_bytes())) as Runner,
            |_, _| Ok(format!("HTTP/2 200\r\nETag: W/\"v1\"\r\n\r\n{}", envelope()).into_bytes()),
            |_, _| Ok(b"HTTP/2 200\r\nETag: \"v1\"\r\nETag: \"v2\"\r\n\r\n{}".to_vec()),
            |_, _| Ok(b"HTTP/2 200\r\nETag: \"v1\"\r\n\r\n{\"tasks\":[]}".to_vec()),
            |_, _| Ok(b"HTTP/2 302\r\n\r\nHTTP/2 200\r\nETag: \"v1\"\r\n\r\n{}".to_vec()),
        ] {
            assert!(get_with(mock, DAV, "", "").is_err());
        }
    }

    #[test]
    fn webdav_put_is_conditional_and_ciphertext_only() {
        let payload = envelope();
        put_with(
            |config, _| {
                assert!(config.contains("request = \"PUT\""));
                assert!(config.contains("If-None-Match: *"));
                assert!(!config.contains("If-Match:"));
                Ok(b"HTTP/2 201\r\n\r\n".to_vec())
            },
            DAV,
            "",
            "",
            None,
            &payload,
        )
        .unwrap();
        let stale = put_with(
            |config, _| {
                assert!(config.contains(r#"If-Match: \"v1\""#));
                assert!(!config.contains("If-None-Match:"));
                Ok(b"HTTP/2 412\r\n\r\n".to_vec())
            },
            DAV,
            "",
            "",
            Some("\"v1\""),
            &payload,
        )
        .unwrap_err();
        assert_eq!(stale, STALE);
        for tag in [
            "*",
            "",
            "v1",
            "W/\"v1\"",
            "\"x\"\nheader = y",
            "\"a\", \"b\"",
        ] {
            assert!(put_with(never_send, DAV, "", "", Some(tag), &payload).is_err());
        }
        let mut unsafe_extra = payload;
        unsafe_extra["tasks"] = json!(["plaintext"]);
        assert!(put_with(never_send, DAV, "", "", None, &unsafe_extra).is_err());
    }

    #[test]
    fn independent_header_body_and_stream_limits() {
        assert!(parse_response(b"HTTP/2 200\r\n\r\nabcd", 3).is_err());
        assert!(parse_response(b"HTTP/2 200\r\nincomplete", 16).is_err());
        let headers = format!("HTTP/2 200\r\nX: {}\r\n\r\n", "x".repeat(HEADER_LIMIT));
        assert!(parse_response(headers.as_bytes(), 1).is_err());
        #[cfg(unix)]
        {
            // A local pipe stand-in verifies that the process reader caps the
            // stream even when the sender ignores the configured size limit.
            let mut echo = Command::new("/bin/cat");
            assert_eq!(run_process(&mut echo, b"12345", 4).unwrap_err(), TOO_LARGE);
        }
    }
}
