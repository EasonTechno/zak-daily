'use strict';

const dns = require('node:dns');
const https = require('node:https');
const { BlockList, isIP } = require('node:net');

const MAX_REQUEST = 256 * 1024;
const MAX_RESPONSE = 1024 * 1024;
const TIMEOUT = 60_000;
const ADDRESS_ERROR = '请输入以 /chat/completions 结尾的公网 HTTPS 接口地址';
const NETWORK_ERROR = '无法连接 AI 服务，请检查网络和接口地址';

// Only route to public unicast destinations. Exclude reserved, link-local,
// documentation, carrier NAT, transition and IPv4-mapped IPv6 addresses.
const denied = new BlockList();
for (const cidr of [
  '0.0.0.0/8', '10.0.0.0/8', '100.64.0.0/10', '127.0.0.0/8', '169.254.0.0/16',
  '172.16.0.0/12', '192.0.0.0/24', '192.0.2.0/24', '192.88.99.0/24',
  '192.168.0.0/16', '198.18.0.0/15', '198.51.100.0/24', '203.0.113.0/24',
  '224.0.0.0/3', '2001::/23', '2001:db8::/32', '2002::/16', '3fff::/20'
]) {
  const [address, prefix] = cidr.split('/');
  denied.addSubnet(address, Number(prefix), isIP(address) === 6 ? 'ipv6' : 'ipv4');
}
const unicast6 = new BlockList();
unicast6.addSubnet('2000::', 3, 'ipv6');

function isPublic(address) {
  if (isIP(address) === 4) return !denied.check(address);
  return isIP(address) === 6 && unicast6.check(address, 'ipv6') && !denied.check(address, 'ipv6');
}

function endpoint(url) {
  if (typeof url !== 'string' || url.length > 512 || !/^https:\/\/[^/]/i.test(url) ||
      /[?#@\\\s\x00-\x1f\x7f]/.test(url) || !URL.canParse(url)) throw new Error(ADDRESS_ERROR);
  const parsed = new URL(url);
  // Require a DNS name. Literal IPs would bypass the custom socket lookup.
  if (!/^(?:[a-z\d][a-z\d-]*\.)+[a-z][a-z\d-]*$/i.test(parsed.hostname) ||
      /\.(?:localhost|local|localdomain|internal|lan|home|arpa)$/i.test(parsed.hostname) ||
      !parsed.pathname.endsWith('/chat/completions')) {
    throw new Error(ADDRESS_ERROR);
  }
  return parsed;
}

// Validate the exact addresses passed to the TLS socket. A second DNS lookup
// could otherwise change the destination between validation and connection.
function publicLookup(hostname, options, callback) {
  dns.lookup(hostname, { all: true }, (error, records) => {
    if (error || !records.length || !records.every(({ address }) => isPublic(address))) {
      return callback(new Error(ADDRESS_ERROR));
    }
    if (options.all) return callback(null, records);
    callback(null, records[0].address, records[0].family);
  });
}

function payload(model, messages) {
  if (typeof model !== 'string' || model.length > 256 || !model.trim() ||
      !Array.isArray(messages) || !messages.length || messages.length > 64) {
    throw new Error('请检查模型名称和消息数量');
  }
  let size = 0;
  const clean = [];
  for (const item of messages) {
    const { role, content } = item || {};
    if (!['user', 'assistant', 'system'].includes(role) || typeof content !== 'string') {
      throw new Error('消息格式不正确');
    }
    size += content.length;
    if (size > MAX_REQUEST) throw new Error('消息过长，请缩短后重试');
    clean.push({ role, content });
  }
  const body = Buffer.from(JSON.stringify({ model: model.trim(), messages: clean, stream: false }));
  if (body.length > MAX_REQUEST) throw new Error('消息过长，请缩短后重试');
  return body;
}

async function aiChat(input) {
  const { url, model, key = '', messages } = input || {};
  const target = endpoint(url);
  if (typeof key !== 'string' || key.length > 4096 || /[^\x21-\x7e]/.test(key)) {
    throw new Error('请检查 API 密钥格式');
  }
  const body = payload(model, messages);
  const headers = { 'Content-Type': 'application/json', Accept: 'application/json', 'Content-Length': body.length };
  if (key) headers.Authorization = 'Bearer ' + key;

  // Node HTTPS has no cookies or redirects. Use an isolated connection and a
  // wall-clock deadline covering DNS, TLS, headers and the entire response.
  const signal = AbortSignal.timeout(TIMEOUT);
  return new Promise((resolve, reject) => {
    function fail(message) { reject(new Error(message)); }
    function networkError() { fail(signal.aborted ? 'AI 服务响应超时，请稍后重试' : NETWORK_ERROR); }
    try {
      const request = https.request(target, {
        method: 'POST', headers, signal, lookup: publicLookup, agent: false,
        rejectUnauthorized: true, maxHeaderSize: 16 * 1024
      }, response => {
        response.on('error', networkError);
        const status = response.statusCode;
        if (status !== 200) {
          // Neither provider error bodies nor low-level errors are safe to log or relay.
          fail(status >= 300 && status < 400 ? '不允许接口重定向，请直接使用最终地址' :
            status === 401 || status === 403 ? '验证失败，请检查 API 密钥和模型权限' :
            status === 429 ? '服务请求过多或额度不足' : 'AI 服务请求失败（HTTP ' + status + '）');
          response.destroy();
          return;
        }
        let size = 0;
        const chunks = [];
        response.on('data', chunk => {
          size += chunk.length;
          if (size > MAX_RESPONSE) {
            fail('AI 服务返回的内容过大');
            response.destroy();
            return;
          }
          chunks.push(chunk);
        });
        response.on('end', () => {
          try {
            const data = JSON.parse(Buffer.concat(chunks).toString('utf8'));
            const text = data?.choices?.[0]?.message?.content;
            if (typeof text === 'string' && text.trim() && (!key || !text.includes(key))) return resolve(text);
          } catch { /* Return only a fixed, non-sensitive message. */ }
          fail('AI 服务返回格式不符，请使用兼容 Chat Completions 的接口');
        });
      });
      request.on('error', networkError);
      request.end(body);
    } catch { networkError(); }
  });
}

module.exports = { aiChat };
