'use strict';

const { contextBridge, ipcRenderer } = require('electron');

// Keep Electron and its event objects in the isolated world.
contextBridge.exposeInMainWorld('zakDesktop', {
  platform: process.platform,
  getSettings: () => ipcRenderer.invoke('zak:settings'),
  setBall: enabled => ipcRenderer.invoke('zak:set-ball', enabled),
  updateCounts: ({ done, total }) => ipcRenderer.send('zak:counts', { done, total }),
  onSettingsChange(callback) {
    if (typeof callback !== 'function') throw new TypeError('Expected a function');
    const listener = (_event, settings) => callback(settings);
    ipcRenderer.on('zak:changed', listener);
    return () => ipcRenderer.removeListener('zak:changed', listener);
  }
});
