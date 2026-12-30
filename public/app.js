const $ = s => document.querySelector(s), ls = localStorage;
const uid = ls.uid ||= crypto.randomUUID();
const allow = () => ls.train !== '0';
const T = {
 id:{pick:'Masukkan gambar',busy:'Memeriksa gambar…',ai:'Buatan AI',real:'Bukan buatan AI',none:'AI belum terpasang',ask:'Menurut kamu, gambar ini apa?',right:'Benar',wrong:'Salah',saved:'Jawaban tersimpan',new:'Percakapan baru',hist:'Riwayat percakapan',empty:'Belum ada percakapan.',del:'Hapus',delAll:'Hapus semua',sure:'Hapus percakapan ini?',note:'Gambar dan koreksimu dipakai melatih AI, dan tetap disimpan tanpa identitas walau dihapus.',change:'Ubah',set:'Pengaturan',notif:'Notifikasi',theme:'Tampilan',light:'Terang',dark:'Gelap',lang:'Bahasa',train:'Izinkan gambar dan jawabanku dipakai melatih AI',about:'Tentang',privacy:'Privasi',policy:'Ketentuan',faq:'Tanya jawab',err:'Gagal. Coba lagi.',type:'Pakai gambar JPG, PNG, atau WebP.',done:'Jawaban sudah siap',blocked:'Notifikasi tidak diizinkan browser'},
 en:{pick:'Add an image',busy:'Checking your image…',ai:'AI generated',real:'Not AI generated',none:'AI is not installed yet',ask:'What do you think this image is?',right:'Correct',wrong:'Wrong',saved:'Answer saved',new:'New chat',hist:'Chat history',empty:'No chats yet.',del:'Delete',delAll:'Delete all',sure:'Delete this chat?',note:'Your images and corrections train the AI and are kept without identity even if you delete them.',change:'Change',set:'Settings',notif:'Notifications',theme:'Appearance',light:'Light',dark:'Dark',lang:'Language',train:'Let my images and answers be used to train the AI',about:'About',privacy:'Privacy',policy:'Terms',faq:'FAQ',err:'Something failed. Try again.',type:'Use a JPG, PNG, or WebP image.',done:'Your answer is ready',blocked:'Your browser blocked notifications'}};
const PAGES = {
 about:{id:[['Tentang ouwds','ouwds memeriksa apakah sebuah gambar buatan AI atau bukan. Dibuat oleh Misyi.'],['Hak cipta','© 2026 Faqih Musyaffa (Misyi). Lisensi Apache 2.0.']],en:[['About ouwds','ouwds checks whether an image is AI generated. Made by Misyi.'],['Copyright','© 2026 Faqih Musyaffa (Misyi). Apache License 2.0.']]},
 privacy:{id:[['Yang disimpan','Gambar yang kamu unggah, nama file, jawaban, koreksimu, dan ID acak di browser ini.'],['Pelatihan AI','Izin pelatihan aktif secara bawaan. Kamu bisa mematikannya di Pengaturan sebelum mengunggah.'],['Menghapus','Jika izin aktif, menghapus percakapan hanya menghilangkannya dari riwayatmu; gambar dan koreksi tetap disimpan tanpa identitas untuk pelatihan. Matikan izin lalu hapus percakapan untuk menghapusnya dari database. Yang sudah dihapus saat izin aktif tidak bisa ditarik lagi.']],en:[['What we store','Images you upload, file names, answers, your corrections, and a random ID in this browser.'],['AI training','Training permission is on by default. You can turn it off in Settings before uploading.'],['Deleting','While permission is on, deleting a chat only removes it from your history; the image and correction are kept without identity for training. Turn permission off, then delete, to remove them from the database. Items deleted while it was on cannot be withdrawn.']]},
 policy:{id:[['Ketentuan','Unggah hanya gambar yang boleh kamu bagikan. Jangan unggah konten ilegal atau data pribadi orang lain.'],['Batasan','Jawaban ouwds bisa salah. Jangan jadikan satu-satunya bukti.']],en:[['Terms','Only upload images you may share. No illegal content or other people’s private data.'],['Limits','ouwds can be wrong. Do not treat its answer as proof.']]},
 faq:{id:[['Apakah selalu benar?','Tidak. Kalau salah, tekan tombol Salah.'],['Wajib menekan Benar?','Tidak, itu opsional.'],['Format apa?','JPG, PNG, atau WebP.']],en:[['Is it always right?','No. If it is wrong, press Wrong.'],['Must I press Correct?','No, it is optional.'],['Which formats?','JPG, PNG, or WebP.']]}};
let lang = ls.lang || 'id'; const t = k => T[lang][k];
const esc = s => String(s).replace(/[&<>"]/g, c => `&#${c.charCodeAt(0)};`);
const theme = () => document.documentElement.dataset.theme = ls.theme || 'light';
const chrome_ = p => { const u='https://ouwds.my.id/'+(p||''); document.querySelector('link[rel=canonical]').href=u; document.title=p&&PAGES[p]?PAGES[p][lang][0][0]+' · ouwds':'ouwds'; document.querySelector('meta[name=theme-color]').content=ls.theme==='dark'?'#0a0a0a':'#fbfbfa'; };
let installer; addEventListener('beforeinstallprompt', e => { e.preventDefault(); installer=e; if(location.pathname==='/settings') render(); });
addEventListener('appinstalled', () => { installer=null; if(location.pathname==='/settings') render(); });
const toast = m => { const e=$('#toast'); e.textContent=m; e.classList.add('on'); clearTimeout(toast.t); toast.t=setTimeout(()=>e.classList.remove('on'),2500); };
const api = async (q='', o={}) => { const r = await fetch('/api/chats'+q, {...o, headers:{'x-uid':uid,'x-train':allow()?'1':'0',...o.headers}}); if(!r.ok) throw r.status; return r.json(); };
const go = p => { history.pushState(0,'',p); render(); };
const title = c => c.label || c.verdict ? t(c.label || c.verdict) + ' · ' + c.name : c.name;

async function list(el) {
  try {
    const rows = await api();
    el.innerHTML = rows.length ? rows.map(c=>`<div class="item"><a href="/chat/${c.id}">${esc(title(c))}</a><button data-del="${c.id}">${t('del')}</button></div>`).join('') + `<div class="row"><button class="btn" data-del="">${t('delAll')}</button></div>` : `<p class="mut">${t('empty')}</p>`;
  } catch { el.textContent = t('err'); }
}
async function shrink(file) {
  if (file.size <= 4e6) return file;
  const im = await createImageBitmap(file), k = Math.min(1, 2048/Math.max(im.width, im.height));
  const c = Object.assign(document.createElement('canvas'), {width:im.width*k, height:im.height*k});
  c.getContext('2d').drawImage(im,0,0,c.width,c.height);
  return new Promise(r => c.toBlob(r,'image/jpeg',.92));
}
async function upload(file) {
  if (!file) return;
  if (!/^image\/(jpeg|png|webp)$/.test(file.type)) return toast(t('type'));
  const d = $('.drop'); d.classList.add('busy'); d.querySelector('span').textContent = t('busy');
  try {
    const r = await api('', {method:'POST', body:await shrink(file), headers:{'content-type':'application/octet-stream','x-name':encodeURIComponent(file.name)}});
    if (document.hidden && ls.notif==='1' && window.Notification?.permission==='granted')
      navigator.serviceWorker.ready.then(s=>s.showNotification('ouwds',{body:t('done'),icon:'/icon.png'}));
    go('/chat/'+r.id);
  } catch { toast(t('err')); render(); }
}
async function chat(id) {
  const app = $('#app'); app.innerHTML = '…';
  try {
    const c = await api('?id='+id);
    if (location.pathname !== '/chat/'+id) return;
    const b = (f, label) => `<button class="btn" data-fb="${f}" data-id="${id}" aria-pressed="${c.feedback===f}">${label}</button>`;
    app.innerHTML = `<img class="shot" src="${c.image}" alt="${esc(c.name)}"><h1>${c.verdict ? t(c.verdict) : t('none')}</h1>`
      + (c.confidence ? `<p class="mut">${Math.round(c.confidence*100)}%</p>` : '')
      + (c.verdict ? `<div class="row">${b('correct',t('right'))}${b('wrong',t('wrong'))}</div>` : `<p>${t('ask')}</p><div class="row">${b('real',t('real'))}${b('ai',t('ai'))}</div>`)
      + `<div class="row"><a class="btn fill" href="/">${t('new')}</a></div>`;
  } catch { app.textContent = t('err'); }
}
function render() {
  document.body.classList.remove('open'); theme(); document.documentElement.lang = lang;
  const app = $('#app'), [, page, id] = location.pathname.split('/');
  chrome_(page);
  if (!page) {
    app.innerHTML = `<label class="drop"><div class="orb"><img class="logo" src="/logo.png" alt="ouwds"></div><span class="btn fill">${t('pick')}</span><input id="file" type="file" accept="image/jpeg,image/png,image/webp" hidden></label>` + (allow()?`<p class="mut">${t('note')} <a href="/settings"><u>${t('change')}</u></a></p>`:'');
    $('#file').onchange = e => upload(e.target.files[0]);
    const d = $('.drop');
    d.ondragover = e => { e.preventDefault(); d.classList.add('over'); };
    d.ondragleave = () => d.classList.remove('over');
    d.ondrop = e => { e.preventDefault(); upload(e.dataTransfer.files[0]); };
  } else if (page==='chat' && id) chat(id);
  else if (page==='history') { app.innerHTML = `<h1>${t('hist')}</h1><div class="list"></div>`; list(app.querySelector('.list')); }
  else if (page==='settings') {
    const box = k => `<label class="set">${t(k)}<input type="checkbox" data-set="${k}" ${(k==='train'?allow():ls[k]==='1')?'checked':''}></label>`;
    const sel = (k, cur, o) => `<label class="set">${t(k)}<select data-set="${k}">${o.map(([v,n])=>`<option value="${v}" ${v===cur?'selected':''}>${n}</option>`).join('')}</select></label>`;
    app.innerHTML = `<h1>${t('set')}</h1>${box('notif')}${sel('theme',ls.theme||'light',[['light',t('light')],['dark',t('dark')]])}${sel('lang',lang,[['id','Indonesia'],['en','English']])}${box('train')}`
      + (installer?`<button class="btn fill" id="install" style="margin:20px 0">${lang==='id'?'Pasang aplikasi':'Install app'}</button>`:'')
      + Object.keys(PAGES).map(p=>`<a class="set" href="/${p}">${t(p)}</a>`).join('');
  } else if (PAGES[page]) app.innerHTML = `<div class="text">${PAGES[page][lang].map(([h,p])=>`<h2>${h}</h2><p>${p}</p>`).join('')}${page==='about'?'<p><a href="https://misyi.my.id" target="_blank" rel="noopener"><u>misyi.my.id</u></a></p>':''}</div>`;
  else go('/');
}
document.addEventListener('click', async e => {
  const a = e.target.closest('a[href^="/"]'), el = e.target.closest('[data-del],[data-fb]');
  if (a) { e.preventDefault(); return go(a.getAttribute('href')); }
  if (e.target.closest('#menu')) {
    document.body.classList.add('open');
    $('#side').innerHTML = `<div class="row"><a class="btn fill" href="/">${t('new')}</a></div><h2><a href="/history">${t('hist')}</a></h2><div class="list"></div>`;
    return list($('#side .list'));
  }
  if (e.target.id==='install' && installer) { await installer.prompt(); installer=null; return render(); }
  if (e.target.id==='shade') return document.body.classList.remove('open');
  if (!el) return;
  try {
    if ('del' in el.dataset) {
      if (!confirm(t('sure'))) return;
      const id = el.dataset.del; await api(id?'?id='+id:'', {method:'DELETE'});
      if (location.pathname.startsWith('/chat/') && (!id || location.pathname.endsWith(id))) go('/'); else render();
    } else {
      await api('?id='+el.dataset.id, {method:'PATCH', headers:{'content-type':'application/octet-stream'}, body:JSON.stringify({feedback:el.dataset.fb})});
      toast(t('saved')); chat(el.dataset.id);
    }
  } catch { toast(t('err')); }
});
document.addEventListener('change', async e => {
  const k = e.target.dataset.set; if (!k) return;
  if (e.target.type==='checkbox') {
    if (k==='notif' && e.target.checked && (!window.Notification || await Notification.requestPermission()!=='granted')) { e.target.checked=false; toast(t('blocked')); }
    ls[k] = e.target.checked ? '1' : '0';
  } else { ls[k] = e.target.value; lang = ls.lang || 'id'; render(); }
});
addEventListener('popstate', render); addEventListener('keydown', e => e.key==='Escape' && document.body.classList.remove('open'));
navigator.serviceWorker?.register('/sw.js'); render();
