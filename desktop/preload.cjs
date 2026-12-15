'use strict';

const { contextBridge, ipcRenderer } = require('electron');

// Keep Electron and its event objects in the isolated world.
function subscribe(channel, callback) {
  if (typeof callback !== 'function') throw new TypeError('Expected a function');
  const listener = (_event, ...args) => callback(...args);
  ipcRenderer.on(channel, listener);
  return () => { ipcRenderer.removeListener(channel, listener); };
}

contextBridge.exposeInMainWorld('zakDesktop', {
  platform: process.platform,
  getSettings: () => ipcRenderer.invoke('zak:settings'),
  setBall: enabled => ipcRenderer.invoke('zak:set-ball', enabled),
  updateCounts: ({ done, total }) => ipcRenderer.send('zak:counts', { done, total }),
  onSettingsChange: callback => subscribe('zak:changed', callback),
  onCapture: callback => subscribe('zak:capture', callback),
  requestReminders: () => ipcRenderer.invoke('zak:request-reminders'),
  setReminders: items => ipcRenderer.invoke('zak:set-reminders', items),
  onReminderClick: callback => subscribe('zak:reminder-click', callback),
  aiChat: input => ipcRenderer.invoke('zak:ai-chat', input)
});
