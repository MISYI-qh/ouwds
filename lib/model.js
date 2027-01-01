// Memanggil mesin ouwds (fungsi Rust di /api/mesin).
const panggil = (aksi, id, body) => {
  const host = process.env.OUWDS_HOST || 'ouwds.vercel.app';
  return fetch(`https://${host}/api/mesin`, {
    method: 'POST', body, signal: AbortSignal.timeout(120000),
    headers: { 'content-type': 'application/octet-stream', 'x-key': process.env.OUWDS_KEY, 'x-id': id, 'x-aksi': aksi },
  }).then(r => { if (!r.ok) throw new Error('mesin ' + r.status); return r.json(); });
};
export async function predict(buffer, id) {
  if (!process.env.OUWDS_KEY) return null;
  try { return await panggil('tebak', id, buffer); } catch (e) { console.error(e); return null; }
}
export async function learn(id, label) {
  if (!process.env.OUWDS_KEY) return;
  try { await panggil('belajar', id, label); } catch (e) { console.error(e); }
}
