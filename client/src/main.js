const { app, BrowserWindow, Tray, Menu, ipcMain, screen } = require('electron');
const path = require('path');
const { pathToFileURL } = require('url');
const fs = require('fs');
const crypto = require('crypto');
const WebSocket = require('ws');
const { startUpdater, setUpdateServer, installUpdate, checkForUpdate } = require('./updater');

const PET_SIZE = { width: 130, height: 130 };
const EDGE_MARGIN = 12;
const WALK_SPEED = 420;
const FRAME_MILLIS = 16;
const RECONNECT_MILLIS = 3000;
const MAX_SENT_HISTORY = 5;
const SPRITE_EXTENSIONS = ['.gif', '.webp', '.png', '.apng', '.svg'];
const COUPLE_FOLDER = 'couple';

if (process.env.BUBU_PROFILE) {
  app.setPath('userData', path.join(app.getPath('appData'), `BubuDudu-${process.env.BUBU_PROFILE}`));
}

if (!app.requestSingleInstanceLock()) app.quit();

const settingsPath = () => path.join(app.getPath('userData'), 'settings.json');
let settings;
let tray;
let petWindow;
let mainWindow;
let socket;
let reconnectTimer;
let status = 'offline';
let partner = null;
let sent = [];
let update = null;
let inbox = [];
let petState = 'home';
let petCorner = null;
let walkTimer = null;
let petSize = PET_SIZE;
let petPosition = { x: 0, y: 0 };
let petSprites = { idle: null, walk: null };

function loadSettings() {
  const defaults = { serverUrl: 'ws://localhost:8787', room: '', name: '', character: 'bubu', userId: crypto.randomUUID() };
  try {
    settings = { ...defaults, ...JSON.parse(fs.readFileSync(settingsPath(), 'utf8')) };
  } catch {
    settings = defaults;
  }
  saveSettings();
}

function saveSettings() {
  fs.mkdirSync(path.dirname(settingsPath()), { recursive: true });
  fs.writeFileSync(settingsPath(), JSON.stringify(settings, null, 2));
}

function isConfigured() {
  return Boolean(settings.serverUrl && settings.room && settings.name);
}

function listSprites(group, pose) {
  const folders = [path.join(app.getPath('userData'), 'pets', group, pose), path.join(__dirname, '..', 'assets', 'pets', group, pose)];
  return folders.flatMap((folder) => {
    try {
      return fs.readdirSync(folder)
        .filter((file) => SPRITE_EXTENSIONS.includes(path.extname(file).toLowerCase()))
        .map((file) => path.join(folder, file));
    } catch {
      return [];
    }
  });
}

function pickSprite(character, pose) {
  const own = listSprites(character, pose);
  const pool = pose === 'idle' ? [...own, ...listSprites(COUPLE_FOLDER, pose)] : own;
  return pool.length ? pathToFileURL(pool[Math.floor(Math.random() * pool.length)]).href : null;
}

function appState() {
  return {
    settings, status, partner, sent, update,
    version: app.getVersion(),
    configured: isConfigured(),
    petsFolder: path.join(app.getPath('userData'), 'pets')
  };
}

function pushAppState() {
  if (mainWindow && !mainWindow.isDestroyed()) mainWindow.webContents.send('app:state', appState());
  if (tray) tray.setToolTip(`BubuDudu - ${status === 'online' ? 'đã kết nối' : 'mất kết nối'}`);
}

function setStatus(next) {
  status = next;
  pushAppState();
}

function sendToServer(payload) {
  if (socket && socket.readyState === WebSocket.OPEN) {
    socket.send(JSON.stringify(payload));
    return true;
  }
  return false;
}

function connect() {
  clearTimeout(reconnectTimer);
  if (socket) {
    socket.removeAllListeners();
    socket.on('error', () => {});
    socket.terminate();
    socket = null;
  }
  partner = null;
  if (!isConfigured()) return setStatus('unconfigured');

  setStatus('connecting');
  try {
    socket = new WebSocket(settings.serverUrl);
  } catch {
    return setStatus('bad_url');
  }
  socket.on('open', () => {
    sendToServer({ type: 'join', room: settings.room, userId: settings.userId, name: settings.name, character: settings.character });
  });
  socket.on('message', (raw) => {
    try {
      handleServerMessage(JSON.parse(raw));
    } catch {}
  });
  socket.on('close', () => {
    setStatus(status === 'room_full' ? 'room_full' : 'offline');
    reconnectTimer = setTimeout(connect, RECONNECT_MILLIS);
  });
  socket.on('error', () => {});
}

function updateSent(ids, patch) {
  sent = sent.map((item) => (ids.includes(item.id) ? { ...item, ...patch } : item));
  pushAppState();
}

function handleServerMessage(data) {
  if (data.type === 'joined') {
    partner = data.partner;
    setStatus('online');
    checkForUpdate();
  } else if (data.type === 'partner') {
    partner = data.partner;
    pushAppState();
  } else if (data.type === 'message') {
    receiveMessage(data.message);
  } else if (data.type === 'delivered') {
    updateSent([data.id], { state: data.queued ? 'queued' : 'delivered' });
  } else if (data.type === 'seen') {
    updateSent(data.ids, { state: 'seen' });
  } else if (data.type === 'error' && data.code === 'no_partner') {
    updateSent([data.id], { state: 'no_partner' });
  } else if (data.type === 'error' && data.code === 'room_full') {
    setStatus('room_full');
    socket.close();
  }
}

function sendMessage(text) {
  const trimmed = String(text || '').trim();
  if (!trimmed) return false;
  const id = crypto.randomUUID();
  if (!sendToServer({ type: 'send', id, text: trimmed })) return false;
  sent = [{ id, text: trimmed, state: 'sending', sentAt: Date.now() }, ...sent].slice(0, MAX_SENT_HISTORY);
  pushAppState();
  return true;
}

function createPetWindow() {
  petWindow = new BrowserWindow({
    ...PET_SIZE,
    show: false,
    frame: false,
    transparent: true,
    resizable: false,
    movable: false,
    focusable: false,
    acceptFirstMouse: true,
    skipTaskbar: true,
    hasShadow: false,
    alwaysOnTop: true,
    backgroundColor: '#00000000',
    webPreferences: { preload: path.join(__dirname, 'preload.js') }
  });
  petWindow.setAlwaysOnTop(true, 'screen-saver');
  petWindow.setVisibleOnAllWorkspaces(true, { visibleOnFullScreen: true });
  petWindow.loadFile(path.join(__dirname, 'pet.html'));
}

function cornerPosition(corner, size) {
  const area = screen.getPrimaryDisplay().workArea;
  return {
    x: corner.right ? area.x + area.width - size.width - EDGE_MARGIN : area.x + EDGE_MARGIN,
    y: corner.bottom ? area.y + area.height - size.height - EDGE_MARGIN : area.y + EDGE_MARGIN
  };
}

function offscreenPosition(corner) {
  const area = screen.getPrimaryDisplay().workArea;
  return {
    x: corner.right ? area.x + area.width + EDGE_MARGIN : area.x - PET_SIZE.width - EDGE_MARGIN,
    y: cornerPosition(corner, PET_SIZE).y
  };
}

function moveTo(position) {
  petPosition = position;
  petWindow.setBounds({ ...position, ...petSize });
}

function resizePet(size) {
  petSize = size;
  if (petState === 'out') moveTo(cornerPosition(petCorner, petSize));
}

function walkTo(target, onArrive) {
  clearInterval(walkTimer);
  const start = { ...petPosition };
  const durationMillis = (Math.hypot(target.x - start.x, target.y - start.y) / WALK_SPEED) * 1000;
  const startedAt = Date.now();
  petWindow.webContents.send('pet:pose', { walking: true, facing: target.x >= start.x ? 'right' : 'left' });
  walkTimer = setInterval(() => {
    const progress = durationMillis ? Math.min((Date.now() - startedAt) / durationMillis, 1) : 1;
    moveTo({
      x: Math.round(start.x + (target.x - start.x) * progress),
      y: Math.round(start.y + (target.y - start.y) * progress)
    });
    if (progress < 1) return;
    clearInterval(walkTimer);
    petWindow.webContents.send('pet:pose', { walking: false });
    onArrive();
  }, FRAME_MILLIS);
}

function pushInbox() {
  petWindow.webContents.send('pet:inbox', { messages: inbox, corner: petCorner, sprites: petSprites });
}

function receiveMessage(message) {
  if (inbox.some((item) => item.id === message.id)) return;
  inbox.push(message);
  if (petState === 'home') {
    petSprites = { idle: pickSprite(message.character, 'idle'), walk: pickSprite(message.character, 'walk') };
    petCorner = { right: Math.random() < 0.5, bottom: Math.random() < 0.5 };
    petSize = PET_SIZE;
    moveTo(offscreenPosition(petCorner));
    petWindow.showInactive();
  }
  pushInbox();
  if (petState === 'home' || petState === 'leaving') {
    petState = 'arriving';
    walkTo(cornerPosition(petCorner, PET_SIZE), () => {
      petState = 'out';
      resizePet(petSize);
    });
  }
}

function dismissPet() {
  if (petState !== 'out' && petState !== 'arriving') return;
  sendToServer({ type: 'seen', ids: inbox.map((item) => item.id) });
  inbox = [];
  pushInbox();
  petState = 'leaving';
  petSize = PET_SIZE;
  moveTo(cornerPosition(petCorner, PET_SIZE));
  walkTo(offscreenPosition(petCorner), () => {
    petState = 'home';
    petWindow.hide();
  });
}

function showMainWindow() {
  if (mainWindow && !mainWindow.isDestroyed()) {
    mainWindow.show();
    mainWindow.focus();
    return;
  }
  mainWindow = new BrowserWindow({
    width: 380,
    height: 560,
    resizable: false,
    title: 'BubuDudu',
    webPreferences: { preload: path.join(__dirname, 'preload.js') }
  });
  mainWindow.setMenuBarVisibility(false);
  mainWindow.loadFile(path.join(__dirname, 'app.html'));
}

function buildTrayMenu() {
  const updateItems = update && update.state === 'available'
    ? [{ label: `Cập nhật lên v${update.version}`, click: installUpdate }, { type: 'separator' }]
    : [];
  tray.setContextMenu(Menu.buildFromTemplate([
    ...updateItems,
    { label: 'Mở BubuDudu', click: showMainWindow },
    { type: 'separator' },
    { label: `Thoát (v${app.getVersion()})`, click: () => app.quit() }
  ]));
}

function createTray() {
  tray = new Tray(path.join(__dirname, '..', 'assets', 'tray.png'));
  buildTrayMenu();
  tray.on('click', showMainWindow);
  pushAppState();
}

function handleUpdateChange(next) {
  update = next;
  buildTrayMenu();
  pushAppState();
}

ipcMain.handle('app:get', () => appState());
ipcMain.handle('app:send', (_event, text) => sendMessage(text));
ipcMain.handle('app:save', (_event, next) => {
  settings = {
    ...settings,
    serverUrl: String(next.serverUrl || '').trim(),
    room: String(next.room || '').trim(),
    name: String(next.name || '').trim(),
    character: next.character === 'dudu' ? 'dudu' : 'bubu'
  };
  saveSettings();
  connect();
  setUpdateServer(settings.serverUrl);
  return appState();
});
ipcMain.on('pet:size', (_event, size) => {
  resizePet({ width: Math.ceil(size.width), height: Math.ceil(size.height) });
});
ipcMain.on('pet:dismiss', dismissPet);
ipcMain.handle('app:update', () => installUpdate());

app.on('second-instance', showMainWindow);
app.on('window-all-closed', () => {});
app.whenReady().then(() => {
  if (process.platform === 'darwin') app.dock.hide();
  loadSettings();
  createPetWindow();
  createTray();
  connect();
  startUpdater(settings.serverUrl, handleUpdateChange);
  if (!isConfigured()) showMainWindow();
});
