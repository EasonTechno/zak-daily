const prefix = 'zak-daily-' + self.registration.scope + '-';
const version = prefix + '1.1.0';
const files = ['./','index.html','style.css','app.js','model.js','planner.js','smart.js','assistant.js','focus.js','plus.css','assistant.css','focus.css','icon-32.png','icon-192.png','icon-512.png','manifest.webmanifest','valley.svg'];
self.addEventListener('install', e=>e.waitUntil(caches.open(version).then(c=>c.addAll(files)).then(()=>self.skipWaiting())));
self.addEventListener('activate',e=>e.waitUntil(caches.keys().then(keys=>Promise.all(keys.filter(k=>k.startsWith(prefix)&&k!==version).map(k=>caches.delete(k)))).then(()=>self.clients.claim())));
self.addEventListener('fetch', e=>{
  if (e.request.method==='GET' && e.request.url.startsWith(self.registration.scope))
    e.respondWith(caches.open(version).then(c=>c.match(e.request)).then(res=>res || fetch(e.request)));
});
