const { app } = require('electron');
const { spawn } = require('child_process');
const fs = require('fs');
const path = require('path');
const crypto = require('crypto');

const CHECK_INTERVAL_MILLIS = 6 * 60 * 60 * 1000;
const MANIFEST_NAME = 'latest.json';

let serverUrl = '';
let onChange = () => {};
let checkTimer = null;
let update = null;

function updatesBaseUrl() {
  const url = new URL(serverUrl);
  url.protocol = url.protocol === 'wss:' ? 'https:' : 'http:';
  url.pathname = '/updates/';
  return url;
}

function isNewer(candidate, current) {
  const a = candidate.split('.').map(Number);
  const b = current.split('.').map(Number);
  for (let i = 0; i < Math.max(a.length, b.length); i++) {
    if ((a[i] || 0) !== (b[i] || 0)) return (a[i] || 0) > (b[i] || 0);
  }
  return false;
}

function setUpdate(next) {
  update = next;
  onChange(update);
}

async function checkForUpdate() {
  if (!serverUrl || (update && update.state !== 'available')) return;
  try {
    const response = await fetch(new URL(MANIFEST_NAME, updatesBaseUrl()));
    if (!response.ok) return;
    const manifest = await response.json();
    const file = manifest.files && manifest.files[process.platform];
    if (file && isNewer(String(manifest.version), app.getVersion())) {
      setUpdate({ version: manifest.version, file, state: 'available' });
    }
  } catch {}
}

async function download(file) {
  const response = await fetch(new URL(encodeURIComponent(file.name), updatesBaseUrl()));
  if (!response.ok) throw new Error(`download ${response.status}`);
  const data = Buffer.from(await response.arrayBuffer());
  if (crypto.createHash('sha512').update(data).digest('base64') !== file.sha512) throw new Error('checksum');
  const folder = fs.mkdtempSync(path.join(app.getPath('temp'), 'bubududu-update-'));
  const target = path.join(folder, file.name);
  fs.writeFileSync(target, data);
  return { folder, target };
}

function installWindows(installer) {
  spawn(installer, ['/S', '--force-run'], { detached: true, stdio: 'ignore' }).unref();
}

function installMac(folder, zip) {
  const appBundle = path.resolve(process.execPath, '..', '..', '..');
  const extracted = path.join(folder, 'extracted');
  const script = [
    'while kill -0 "$1" 2>/dev/null; do sleep 0.3; done',
    'mkdir -p "$3" && ditto -x -k "$2" "$3"',
    'new_app=$(find "$3" -maxdepth 1 -name "*.app" | head -n 1)',
    '[ -n "$new_app" ] || exit 1',
    'rm -rf "$4" && mv "$new_app" "$4"',
    'open "$4"'
  ].join('\n');
  spawn('/bin/sh', ['-c', script, 'update', String(process.pid), zip, extracted, appBundle], { detached: true, stdio: 'ignore' }).unref();
}

async function installUpdate() {
  if (!update || update.state !== 'available') return;
  if (!app.isPackaged) return setUpdate({ ...update, state: 'dev_build' });
  setUpdate({ ...update, state: 'downloading' });
  try {
    const { folder, target } = await download(update.file);
    if (process.platform === 'win32') installWindows(target);
    else if (process.platform === 'darwin') installMac(folder, target);
    else throw new Error('unsupported platform');
    app.quit();
  } catch {
    setUpdate({ ...update, state: 'error' });
  }
}

function startUpdater(url, listener) {
  serverUrl = url;
  onChange = listener;
  clearInterval(checkTimer);
  checkTimer = setInterval(checkForUpdate, CHECK_INTERVAL_MILLIS);
  checkForUpdate();
}

function setUpdateServer(url) {
  serverUrl = url;
  checkForUpdate();
}

module.exports = { startUpdater, setUpdateServer, installUpdate, checkForUpdate };
