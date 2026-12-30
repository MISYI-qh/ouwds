const C='ouwds-v2', SHELL=['/','/style.css','/app.js','/logo.png','/icon.png','/manifest.webmanifest'];
self.addEventListener('install',e=>e.waitUntil(caches.open(C).then(c=>c.addAll(SHELL)).then(()=>self.skipWaiting())));
self.addEventListener('activate',e=>e.waitUntil(caches.keys().then(k=>Promise.all(k.filter(n=>n!==C).map(n=>caches.delete(n)))).then(()=>self.clients.claim())));
self.addEventListener('fetch',e=>{const u=new URL(e.request.url);
 if(e.request.method!=='GET'||u.origin!==location.origin||u.pathname.startsWith('/api/'))return;
 const key=e.request.mode==='navigate'?'/':e.request;
 e.respondWith(fetch(e.request).then(r=>{if(r.ok&&(key!=='/'||r.headers.get('content-type')?.includes('text/html'))&&!/\.(txt|xml)$/.test(u.pathname)){const c=r.clone();caches.open(C).then(x=>x.put(key,c));}return r;}).catch(()=>caches.match(key)));});
self.addEventListener('notificationclick',e=>{e.notification.close();e.waitUntil(clients.openWindow('/'))});
