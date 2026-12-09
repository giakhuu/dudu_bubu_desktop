const http = require('http');
const fs = require('fs');
const path = require('path');
const { WebSocketServer } = require('ws');

const PORT = Number(process.env.PORT) || 8787;
const MAX_TEXT_LENGTH = 1000;
const MAX_ROOM_LENGTH = 64;
const MAX_NAME_LENGTH = 32;
const HEARTBEAT_MILLIS = 30000;
const CHARACTERS = ['bubu', 'dudu'];
const UPDATES_DIR = path.join(__dirname, 'updates');
const UPDATES_PREFIX = '/updates/';

const rooms = new Map();

function getRoom(code) {
  if (!rooms.has(code)) rooms.set(code, { members: new Map() });
  return rooms.get(code);
}

function send(socket, payload) {
  if (socket && socket.readyState === socket.OPEN) socket.send(JSON.stringify(payload));
}

function partnerOf(room, userId) {
  for (const [id, member] of room.members) if (id !== userId) return member;
  return null;
}

function publicProfile(member) {
  return member ? { name: member.name, character: member.character, online: Boolean(member.socket) } : null;
}

function handleJoin(socket, data) {
  const code = String(data.room || '').trim().slice(0, MAX_ROOM_LENGTH);
  const userId = String(data.userId || '');
  if (!code || !userId) return send(socket, { type: 'error', code: 'bad_join' });

  const room = getRoom(code);
  if (!room.members.has(userId) && room.members.size >= 2) {
    return send(socket, { type: 'error', code: 'room_full' });
  }

  const member = room.members.get(userId) || { pending: [] };
  if (member.socket && member.socket !== socket) member.socket.close(4000, 'replaced');
  member.name = String(data.name || 'Ẩn danh').slice(0, MAX_NAME_LENGTH);
  member.character = CHARACTERS.includes(data.character) ? data.character : 'bubu';
  member.socket = socket;
  room.members.set(userId, member);
  socket.session = { code, userId };

  const partner = partnerOf(room, userId);
  send(socket, { type: 'joined', partner: publicProfile(partner) });
  for (const message of member.pending.splice(0)) send(socket, { type: 'message', message });
  if (partner) send(partner.socket, { type: 'partner', partner: publicProfile(member) });
}

function handleSend(socket, data) {
  const room = rooms.get(socket.session.code);
  const sender = room.members.get(socket.session.userId);
  const partner = partnerOf(room, socket.session.userId);
  const id = String(data.id || '');
  const text = String(data.text || '').trim().slice(0, MAX_TEXT_LENGTH);
  if (!id || !text) return;
  if (!partner) return send(socket, { type: 'error', code: 'no_partner', id });

  const message = { id, text, from: sender.name, character: sender.character, sentAt: Date.now() };
  if (partner.socket) send(partner.socket, { type: 'message', message });
  else partner.pending.push(message);
  send(socket, { type: 'delivered', id, queued: !partner.socket });
}

function handleSeen(socket, data) {
  const room = rooms.get(socket.session.code);
  const partner = partnerOf(room, socket.session.userId);
  const ids = Array.isArray(data.ids) ? data.ids.map(String) : [];
  if (partner && ids.length) send(partner.socket, { type: 'seen', ids });
}

function handleClose(socket) {
  if (!socket.session) return;
  const room = rooms.get(socket.session.code);
  const member = room.members.get(socket.session.userId);
  if (member.socket !== socket) return;
  member.socket = null;
  const partner = partnerOf(room, socket.session.userId);
  if (partner) send(partner.socket, { type: 'partner', partner: publicProfile(member) });
}

function serveUpdate(request, response) {
  const name = decodeURIComponent(new URL(request.url, 'http://localhost').pathname.slice(UPDATES_PREFIX.length));
  const file = path.join(UPDATES_DIR, path.basename(name));
  if (request.method !== 'GET' || !request.url.startsWith(UPDATES_PREFIX) || !name || !fs.existsSync(file)) {
    response.writeHead(404).end();
    return;
  }
  response.writeHead(200, { 'Content-Length': fs.statSync(file).size, 'Cache-Control': 'no-store' });
  fs.createReadStream(file).pipe(response);
}

const httpServer = http.createServer(serveUpdate);
const server = new WebSocketServer({ server: httpServer, maxPayload: 16 * 1024 });

server.on('connection', (socket) => {
  socket.isAlive = true;
  socket.on('pong', () => { socket.isAlive = true; });
  socket.on('close', () => handleClose(socket));
  socket.on('error', () => {});
  socket.on('message', (raw) => {
    let data;
    try { data = JSON.parse(raw); } catch { return; }
    if (data.type === 'join') return handleJoin(socket, data);
    if (!socket.session) return send(socket, { type: 'error', code: 'not_joined' });
    if (data.type === 'send') return handleSend(socket, data);
    if (data.type === 'seen') return handleSeen(socket, data);
  });
});

setInterval(() => {
  for (const socket of server.clients) {
    if (!socket.isAlive) { socket.terminate(); continue; }
    socket.isAlive = false;
    socket.ping();
  }
}, HEARTBEAT_MILLIS);

httpServer.listen(PORT, () => console.log(`BubuDudu server listening on ws://0.0.0.0:${PORT}`));
