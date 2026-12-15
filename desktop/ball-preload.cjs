'use strict';

const { ipcRenderer } = require('electron');

window.addEventListener('DOMContentLoaded', () => {
  const button = document.querySelector('button');
  const badge = button.querySelector('span');
  const progress = button.querySelector('.progress');

  ipcRenderer.on('zak:progress', (_event, { done, total }) => {
    const remaining = total - done;
    badge.hidden = remaining === 0;
    badge.textContent = remaining > 99 ? '99+' : String(remaining);
    progress.setAttribute('stroke-dasharray', `${total ? done * 100 / total : 0} 100`);
    const status = total ? `今日完成 ${done}/${total}，剩余 ${remaining} 项` : '今日暂无任务';
    button.title = `${status} · 点击显示或隐藏日程清单 · 拖动可移动`;
    button.setAttribute('aria-label', button.title);
  });

  // Pointer capture keeps the gesture alive even outside this small window.
  // The main process obtains coordinates from the OS, in device-independent pixels.
  let pointer = null;
  button.addEventListener('pointerdown', event => {
    if (event.button !== 0 || pointer !== null) return;
    pointer = event.pointerId;
    button.setPointerCapture(pointer);
    ipcRenderer.send('zak:gesture', 'start');
  });
  button.addEventListener('pointermove', event => {
    if (event.pointerId === pointer) ipcRenderer.send('zak:gesture', 'move');
  });
  function finish(event) {
    if (event.pointerId !== pointer) return;
    pointer = null;
    ipcRenderer.send('zak:gesture', event.type === 'pointerup' ? 'end' : 'cancel');
  }
  button.addEventListener('pointerup', finish);
  button.addEventListener('pointercancel', finish);
  button.addEventListener('lostpointercapture', finish);
  button.addEventListener('click', event => {
    // Keyboard activation produces a click with no associated pointer gesture.
    if (event.detail === 0) ipcRenderer.send('zak:gesture', 'activate');
  });
});
