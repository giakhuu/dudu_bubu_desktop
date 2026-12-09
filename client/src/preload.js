const { contextBridge, ipcRenderer } = require('electron');

const listen = (channel) => (callback) => ipcRenderer.on(channel, (_event, payload) => callback(payload));

contextBridge.exposeInMainWorld('bubu', {
  getState: () => ipcRenderer.invoke('app:get'),
  saveSettings: (settings) => ipcRenderer.invoke('app:save', settings),
  sendMessage: (text) => ipcRenderer.invoke('app:send', text),
  installUpdate: () => ipcRenderer.invoke('app:update'),
  onState: listen('app:state'),
  onInbox: listen('pet:inbox'),
  onPose: listen('pet:pose'),
  setSize: (size) => ipcRenderer.send('pet:size', size),
  dismiss: () => ipcRenderer.send('pet:dismiss')
});
