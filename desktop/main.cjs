'use strict';

const { app, BrowserWindow, dialog, globalShortcut, ipcMain, Menu, nativeImage, screen, session, Tray } = require('electron');
const path = require('node:path');
const fs = require('node:fs');
const { fileURLToPath } = require('node:url');

const mac = process.platform === 'darwin';
const web = path.resolve(__dirname, '../web');
const index = path.join(web, 'index.html');
const ballPage = path.join(__dirname, 'ball.html');
const ballStyle = path.join(__dirname, 'ball.css');
const ballSize = 80;
const shortcut = mac ? 'Cmd+Shift+Space' : 'Ctrl+Shift+Space';
const title = 'Zak Daily 日程清单';

let mainWindow, ballWindow, tray, prefsPath, gesture;
let quitting = false;
let registered = false;
let ballEnabled = true;
let position;
let counts = { done: 0, total: 0 };

function readPreferences() {
  prefsPath = path.join(app.getPath('userData'), 'desktop-settings.json');
  try {
    const prefs = JSON.parse(fs.readFileSync(prefsPath, 'utf8'));
    if (typeof prefs.ball === 'boolean') ballEnabled = prefs.ball;
    const p = prefs.position;
    if ([p?.x, p?.y].every(n => Number.isInteger(n) && Math.abs(n) < 1000000)) {
      position = { x: p.x, y: p.y };
    }
  } catch (error) {
    if (error.code !== 'ENOENT') console.warn('无法读取桌面设置', error);
  }
}

function savePreferences() {
  try {
    const temp = prefsPath + '.tmp';
    fs.writeFileSync(temp, JSON.stringify({ ball: ballEnabled, position }), { mode: 0o600 });
    fs.renameSync(temp, prefsPath);
  } catch (error) {
    console.warn('无法保存桌面设置', error);
  }
}

function settings() {
  return { ball: ballEnabled, shortcut, registered };
}

// This session only needs the bundled UI, in-memory exports and embedded images.
function secureSession() {
  const local = session.defaultSession;
  local.setPermissionRequestHandler((_contents, _permission, respond) => respond(false));
  local.setPermissionCheckHandler(() => false);
  local.webRequest.onBeforeRequest(({ url }, respond) => {
    let allow = url.startsWith('blob:') || url.startsWith('data:');
    if (url.startsWith('file:')) {
      try {
        const file = path.resolve(fileURLToPath(url));
        allow = file.startsWith(web + path.sep) || file === ballPage || file === ballStyle;
      } catch { /* Invalid local URLs are blocked. */ }
    }
    respond({ cancel: !allow });
  });
  local.webRequest.onHeadersReceived(({ resourceType, responseHeaders }, respond) => {
    if (resourceType !== 'mainFrame') return respond({});
    const policy = "default-src 'none'; script-src 'self'; style-src 'self' 'unsafe-inline'; " +
      "img-src 'self' data:; font-src 'self' data:; manifest-src 'self'; " +
      "base-uri 'none'; form-action 'none'; frame-ancestors 'none'";
    respond({ responseHeaders: { ...responseHeaders, 'Content-Security-Policy': [policy] } });
  });
  local.on('will-download', (event, item, contents) => {
    if (contents !== mainWindow?.webContents || !item.getURL().startsWith('blob:') ||
        !item.getFilename().toLowerCase().endsWith('.json')) {
      event.preventDefault();
    }
  });
}

function createWindow(options, preload) {
  const win = new BrowserWindow({
    ...options,
    show: false,
    webPreferences: {
      preload: path.join(__dirname, preload),
      sandbox: true,
      contextIsolation: true,
      nodeIntegration: false,
      webSecurity: true,
      spellcheck: false
    }
  });
  win.webContents.setWindowOpenHandler(() => ({ action: 'deny' }));
  win.webContents.on('will-frame-navigate', event => event.preventDefault());
  win.webContents.on('will-attach-webview', event => event.preventDefault());
  return win;
}

function trusted(event, win, page) {
  if (!win || win.isDestroyed() || event.sender !== win.webContents ||
      event.senderFrame !== win.webContents.mainFrame) return false;
  try { return fileURLToPath(event.senderFrame.url) === page; }
  catch { return false; }
}

function showMain() {
  if (!mainWindow || mainWindow.isDestroyed()) return;
  if (mac && app.isHidden()) app.show();
  if (mainWindow.isMinimized()) mainWindow.restore();
  mainWindow.show();
  mainWindow.focus();
}

function toggleMain() {
  if (mac && app.isHidden()) return showMain();
  if (mainWindow?.isVisible() && !mainWindow.isMinimized()) mainWindow.hide();
  else showMain();
}

function constrain(point, area) {
  return {
    x: Math.max(area.x, Math.min(point.x, area.x + area.width - ballSize)),
    y: Math.max(area.y, Math.min(point.y, area.y + area.height - ballSize))
  };
}

function restoreBall() {
  if (!ballWindow || ballWindow.isDestroyed()) return;
  const primary = screen.getPrimaryDisplay().workArea;
  const area = position && screen.getAllDisplays().find(({ workArea: a }) =>
    position.x + ballSize > a.x && position.x < a.x + a.width &&
    position.y + ballSize > a.y && position.y < a.y + a.height
  )?.workArea;
  const target = area ? constrain(position, area) : constrain({
    x: primary.x + primary.width - ballSize - 12,
    y: primary.y + Math.round((primary.height - ballSize) / 2)
  }, primary);
  ballWindow.setPosition(target.x, target.y, false);
}

function handleGesture(phase) {
  if (!ballEnabled) return;
  if (phase === 'activate') return toggleMain();
  if (phase === 'start') {
    gesture = { cursor: screen.getCursorScreenPoint(), bounds: ballWindow.getBounds(), moved: false };
    return;
  }
  if (!gesture || !['move', 'end', 'cancel'].includes(phase)) return;
  const cursor = screen.getCursorScreenPoint();
  const dx = cursor.x - gesture.cursor.x;
  const dy = cursor.y - gesture.cursor.y;
  if (phase !== 'cancel' && (gesture.moved || Math.hypot(dx, dy) >= 4)) {
    gesture.moved = true;
    position = constrain({ x: gesture.bounds.x + dx, y: gesture.bounds.y + dy },
      screen.getDisplayNearestPoint(cursor).workArea);
    ballWindow.setPosition(position.x, position.y, false);
  }
  if (phase !== 'move') {
    if (gesture.moved) savePreferences();
    else if (phase === 'end') toggleMain();
    gesture = null;
  }
}

function refreshCounts() {
  const { done, total } = counts;
  tray?.setToolTip(total ? `${title} · 今日完成 ${done}/${total}` : title);
  if (ballWindow && !ballWindow.isDestroyed()) ballWindow.webContents.send('zak:progress', counts);
}

function showBall() {
  if (ballWindow && !ballWindow.isDestroyed()) {
    restoreBall();
    ballWindow.showInactive();
    return;
  }
  ballWindow = createWindow({
    width: ballSize, height: ballSize, frame: false, transparent: true,
    resizable: false, maximizable: false, minimizable: false, fullscreenable: false,
    hasShadow: false, skipTaskbar: true, alwaysOnTop: true, acceptFirstMouse: true
  }, 'ball-preload.cjs');
  if (mac) ballWindow.setVisibleOnAllWorkspaces(true, { skipTransformProcessType: true });
  restoreBall();
  ballWindow.on('close', event => {
    if (quitting) return;
    event.preventDefault();
    setBall(false);
  });
  ballWindow.webContents.on('context-menu', () => desktopMenu().popup({ window: ballWindow }));
  ballWindow.webContents.on('did-finish-load', refreshCounts);
  ballWindow.once('ready-to-show', () => {
    if (ballEnabled && !quitting) ballWindow.showInactive();
  });
  ballWindow.loadFile(ballPage).catch(error => {
    if (quitting) return;
    console.warn('无法打开悬浮球', error);
    setBall(false);
    ballWindow.destroy();
  });
}

function setBall(enabled) {
  ballEnabled = enabled;
  gesture = null;
  if (enabled) showBall();
  else if (ballWindow && !ballWindow.isDestroyed()) ballWindow.hide();
  savePreferences();
  tray?.setContextMenu(desktopMenu());
  mainWindow.webContents.send('zak:changed', settings());
  return settings();
}

function installIpc() {
  ipcMain.handle('zak:settings', event => {
    if (!trusted(event, mainWindow, index)) throw new Error('无效窗口');
    return settings();
  });
  ipcMain.handle('zak:set-ball', (event, enabled) => {
    if (!trusted(event, mainWindow, index) || typeof enabled !== 'boolean') throw new Error('无效设置');
    return setBall(enabled);
  });
  ipcMain.on('zak:counts', (event, value) => {
    if (!trusted(event, mainWindow, index)) return;
    const { done, total } = value || {};
    if (!Number.isSafeInteger(done) || !Number.isSafeInteger(total) || done < 0 || done > total) return;
    counts = { done, total };
    refreshCounts();
  });
  ipcMain.on('zak:gesture', (event, phase) => {
    if (trusted(event, ballWindow, ballPage)) handleGesture(phase);
  });
}

function desktopMenu() {
  return Menu.buildFromTemplate([
    { label: '打开日程清单', click: showMain },
    { label: '显示桌面悬浮球', type: 'checkbox', checked: ballEnabled, click: item => setBall(item.checked) },
    { type: 'separator' },
    { label: '退出 Zak Daily', click: () => app.quit() }
  ]);
}

function installMenus() {
  Menu.setApplicationMenu(mac ? Menu.buildFromTemplate([
    { label: 'Zak Daily', submenu: [
      { role: 'about', label: '关于 Zak Daily' },
      { type: 'separator' },
      { role: 'hide', label: '隐藏 Zak Daily' },
      { role: 'hideOthers', label: '隐藏其他应用' },
      { role: 'unhide', label: '全部显示' },
      { type: 'separator' },
      { role: 'quit', label: '退出 Zak Daily' }
    ] },
    { label: '编辑', submenu: [
      { role: 'undo', label: '撤销' }, { role: 'redo', label: '重做' }, { type: 'separator' },
      { role: 'cut', label: '剪切' }, { role: 'copy', label: '复制' },
      { role: 'paste', label: '粘贴' }, { role: 'selectAll', label: '全选' }
    ] },
    { label: '窗口', submenu: [
      { role: 'minimize', label: '最小化' }, { role: 'close', label: '关闭窗口' },
      { label: '打开日程清单', click: showMain }
    ] }
  ]) : null);
  try {
    const size = mac ? 18 : 16;
    const icon = nativeImage.createFromPath(path.join(web, 'icon-32.png'));
    const trayIcon = icon.resize({ width: size, height: size });
    trayIcon.addRepresentation({ scaleFactor: 2, buffer: icon.resize({ width: size * 2 }).toPNG() });
    tray = new Tray(trayIcon);
    tray.setContextMenu(desktopMenu());
    tray.setToolTip(title);
    if (!mac) tray.on('click', showMain);
  } catch (error) {
    console.warn('无法创建托盘图标', error);
    tray?.destroy();
    tray = undefined;
  }
}

async function start() {
  readPreferences();
  secureSession();
  installIpc();
  installMenus();
  mainWindow = createWindow({
    title, width: 1180, height: 810, minWidth: 720, minHeight: 520,
    icon: path.join(web, 'icon-512.png'), backgroundColor: '#f6f9f5'
  }, 'preload.cjs');
  mainWindow.on('close', event => {
    if (quitting) return;
    event.preventDefault();
    if (tray || mac) mainWindow.hide();
    else app.quit();
  });
  try {
    registered = globalShortcut.register('CommandOrControl+Shift+Space', () => {
      if (mainWindow.isFocused()) toggleMain();
      else showMain();
    });
  } catch (error) {
    console.warn('无法注册快捷键', error);
  }
  for (const change of ['display-removed', 'display-added', 'display-metrics-changed']) {
    screen.on(change, restoreBall);
  }
  await mainWindow.loadFile(index);
  if (quitting) return;
  showMain();
  if (ballEnabled) showBall();
}

if (!app.requestSingleInstanceLock()) {
  app.quit();
} else {
  if (process.platform === 'win32') app.setAppUserModelId('com.zakdaily.desktop');
  app.on('second-instance', showMain);
  app.on('activate', showMain);
  app.on('before-quit', () => {
    quitting = true;
    if (app.isReady()) session.defaultSession.flushStorageData();
  });
  app.on('will-quit', () => globalShortcut.unregisterAll());
  app.whenReady().then(start).catch(error => {
    if (quitting) return;
    dialog.showErrorBox('无法启动 Zak Daily', error.message);
    app.quit();
  });
}
