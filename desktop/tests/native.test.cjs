'use strict';

const test = require('node:test');
const assert = require('node:assert/strict');
const dns = require('node:dns');
const https = require('node:https');
const { EventEmitter } = require('node:events');
const { Readable } = require('node:stream');
const { aiChat } = require('../chat.cjs');
const { createReminders } = require('../reminders.cjs');

const config = {
  url: 'https://api.example.org/v1/chat/completions',
  model: 'example-model',
  key: 'test-only',
  messages: [{ role: 'user', content: '周一开会' }]
};

function mockRequest(t, onRequest) {
  return t.mock.method(https, 'request', (target, options, done) => {
    const req = new EventEmitter();
    req.end = body => {
      const respond = (statusCode, ...chunks) => {
        const res = Readable.from(chunks.map(chunk => Buffer.from(chunk)));
        res.statusCode = statusCode;
        done(res);
      };
      onRequest({ req, options, body, target, respond });
    };
    return req;
  });
}

test('invalid addresses, headers and oversized messages never leave the process', async t => {
  const request = mockRequest(t, () => {});
  for (const url of [
    'http://api.example.org/', 'file:///local', 'https://localhost', 'https://a.local/v1/chat/completions',
    'https://10.1.1.1', 'https://172.27.0.4', 'https://[fc00::1]', 'https://[::1]',
    'https://[::ffff:7f00:1]', 'https://2130706433/chat/completions', 'https://0x7f.1/', 'https://100.64.1.1',
    'https://169.254.169.254/', 'https://192.168.1.3', 'https://192.0.2.3',
    'https://user:pass@api.example.org/v1/chat/completions', 'https://api.example.org/v1/chat/completions?key=test-only'
  ]) await assert.rejects(aiChat({ ...config, url }), /HTTPS/);
  await assert.rejects(aiChat({ ...config, key: 'test\r\nx:y' }), /密钥/);
  await assert.rejects(aiChat({ ...config, messages: [{ role: 'user', content: '字'.repeat(100_000) }] }), /过长/);
  await assert.rejects(aiChat({ ...config, messages: [{ role: 'tool', content: '' }] }), /格式/);
  assert.equal(request.mock.callCount(), 0);
});

test('check all DNS answers in the socket lookup, including mixed IPv4 and IPv6', async t => {
  let lookup;
  mockRequest(t, ({ options, respond }) => {
    lookup = options.lookup;
    respond(200, '{"choices":[{"message":{"content":"ok"}}]}');
  });
  await aiChat(config);
  const records = [{ address: '8.8.8.8', family: 4 }, { address: '2606:4700:4700::1111', family: 6 }];
  t.mock.method(dns, 'lookup', (_host, _opts, cb) => cb(null, records));
  function resolve(all) {
    return new Promise((accept, reject) => lookup('api.example.org', { all }, (err, value) =>
      err ? reject(err) : accept(value)));
  }
  assert.deepEqual(await resolve(true), records);
  assert.equal(await resolve(false), records[0].address);
  records.push({ address: 'fe80::1', family: 6 });
  await assert.rejects(resolve(true), /HTTPS/);
  await assert.rejects(resolve(false), /HTTPS/);
});

test('only send chat fields and the explicitly provided API key', async t => {
  let sent;
  mockRequest(t, args => {
    sent = args;
    args.respond(200, '{"choices":[{"message":{"content":"', '周一开会"}}]}');
  });
  const result = await aiChat({ ...config, extra: true, messages: [{ ...config.messages[0], extra: true }] });
  assert.equal(result, '周一开会');
  assert.deepEqual(JSON.parse(sent.body), { model: config.model, messages: config.messages, stream: false });
  assert.equal(sent.options.method, 'POST');
  assert.equal(sent.options.rejectUnauthorized, true);
  assert.equal(sent.options.agent, false);
  assert.equal(sent.options.headers.Authorization, 'Bearer test-only');
  assert.ok(sent.options.signal instanceof AbortSignal);
  await aiChat({ ...config, key: '' });
  assert.equal(sent.options.headers.Authorization, undefined);
});

test('do not follow redirects, expose remote error bodies or accept oversized responses', async t => {
  const request = mockRequest(t, ({ respond }) => respond(307, 'private'));
  await assert.rejects(aiChat(config), /重定向/);
  assert.equal(request.mock.callCount(), 1);
  request.mock.restore();
  const failed = mockRequest(t, ({ respond }) => respond(401, 'test-only'));
  await assert.rejects(aiChat(config), err => /验证失败/.test(err.message) && !err.message.includes('test-only'));
  failed.mock.restore();
  mockRequest(t, ({ respond }) => respond(200, 'a'.repeat(1024 * 1024), 'b'));
  await assert.rejects(aiChat(config), /过大/);
});

test('reminder refresh coalesces IDs, replaces edits, and cancels deleted tasks', t => {
  t.mock.timers.enable({ apis: ['Date', 'setTimeout'], now: 100 });
  const seen = [];
  const reminders = createReminders(task => seen.push(task.title));
  const task = { title: '开会', id: 'one', at: 500 };
  const second = { title: '报告', id: 'two', at: 600 };
  assert.equal(reminders.replace([task, task, second]), true);
  assert.equal(reminders.replace([null]), false);
  t.mock.timers.tick(200);
  const edited = { ...task, title: '周会', at: 400 };
  reminders.replace([edited, edited, second]);
  t.mock.timers.tick(100);
  assert.deepEqual(seen, ['周会']);
  reminders.replace([edited, second]);
  reminders.replace([]);
  t.mock.timers.tick(400);
  assert.deepEqual(seen, ['周会']);
});

test('resume recovers due notifications exactly once and skips expired tasks at launch', t => {
  t.mock.timers.enable({ apis: ['Date', 'setTimeout'], now: 500 });
  const seen = [];
  const reminders = createReminders(task => seen.push(task.id));
  const task = { title: '开会', id: 'one', at: 1000 };
  const items = [task, { ...task, id: 'past', at: 1 }, { ...task, id: 'next', at: 50 * 86400000 }];
  reminders.replace(items);
  t.mock.timers.setTime(10000);
  reminders.check();
  reminders.check();
  reminders.replace(items);
  assert.deepEqual(seen, ['one']);
  t.mock.timers.setTime(51 * 86400000);
  reminders.check();
  assert.deepEqual(seen, ['one', 'next']);
});

test('deadline aborts a hung request with no request details in the error', async t => {
  const controller = new AbortController();
  let deadline;
  t.mock.method(AbortSignal, 'timeout', ms => {
    deadline = ms;
    return controller.signal;
  });
  mockRequest(t, ({ options, req }) => {
    options.signal.addEventListener('abort', () => req.emit('error', new Error('test-only')));
  });
  const pending = aiChat(config);
  assert.equal(deadline, 60_000);
  controller.abort();
  await assert.rejects(pending, err => /超时/.test(err.message) && !err.message.includes('test-only'));
});

test('refreshing exactly at the deadline does not lose or repeat a reminder', t => {
  t.mock.timers.enable({ apis: ['Date', 'setTimeout'], now: 100 });
  const seen = [];
  const reminders = createReminders(task => seen.push(task.id));
  const task = { title: '开会', id: 'one', at: 500 };
  reminders.replace([task]);
  t.mock.timers.setTime(500);
  reminders.replace([task]);
  reminders.replace([task]);
  reminders.check();
  assert.deepEqual(seen, ['one']);
});
