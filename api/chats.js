import { neon } from '@neondatabase/serverless';
import { MongoClient, Binary } from 'mongodb';
import { predict, learn } from '../lib/model.js';

export const config = { api: { bodyParser: false } };
let ready, mongo;
async function db() {
  const sql = neon(process.env.DATABASE_URL);
  ready ||= sql`CREATE TABLE IF NOT EXISTS chats(
    id uuid PRIMARY KEY, uid uuid NOT NULL, name text, verdict text, confidence real,
    label text, feedback text, train boolean NOT NULL DEFAULT false,
    created_at timestamptz NOT NULL DEFAULT now())`.catch(e => { ready = null; throw e; });
  await ready;
  mongo ||= new MongoClient(process.env.MONGODB_URI).connect().catch(e => { mongo = null; throw e; });
  return { sql, images: (await mongo).db('ouwds').collection('images') };
}
const UUID = /^[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$/i;
const sniff = b => b[0] === 0xff && b[1] === 0xd8 ? 'image/jpeg'
  : b.subarray(1, 4).toString() === 'PNG' ? 'image/png'
  : b.subarray(8, 12).toString() === 'WEBP' ? 'image/webp' : null;
async function read(req) {
  const parts = []; let n = 0;
  for await (const c of req) { n += c.length; if (n > 4_200_000) throw Object.assign(new Error('big'), { code: 413 }); parts.push(c); }
  return Buffer.concat(parts);
}

export default async function handler(req, res) {
  res.setHeader('Cache-Control', 'no-store');
  const uid = req.headers['x-uid'];
  const id = new URL(req.url, 'http://x').searchParams.get('id');
  const ANON = '00000000-0000-0000-0000-000000000000';
  if (!UUID.test(uid || '') || uid === ANON || (id && !UUID.test(id))) return res.status(400).json({ error: 'bad request' });
  try {
    const { sql, images } = await db();
    if (req.method === 'GET' && !id)
      return res.json(await sql`SELECT id,name,verdict,label,created_at FROM chats WHERE uid=${uid} ORDER BY created_at DESC LIMIT 100`);
    if (req.method === 'GET') {
      const [row] = await sql`SELECT * FROM chats WHERE id=${id} AND uid=${uid}`;
      if (!row) return res.status(404).json({ error: 'not found' });
      const img = await images.findOne({ _id: id, uid });
      return res.json({ ...row, image: img && `data:${img.mime};base64,${img.data.toString('base64')}` });
    }
    if (req.method === 'POST') {
      const buf = await read(req), mime = sniff(buf);
      if (!mime) return res.status(415).json({ error: 'type' });
      const nid = crypto.randomUUID(), train = req.headers['x-train'] === '1';
      let name = 'gambar';
      try { name = decodeURIComponent(req.headers['x-name'] || name).slice(0, 120); } catch {}
      const out = await predict(buf, nid);
      await images.insertOne({ _id: nid, uid, mime, data: new Binary(buf) });
      await sql`INSERT INTO chats(id,uid,name,verdict,confidence,train) VALUES(${nid},${uid},${name},${out?.verdict ?? null},${out?.confidence ?? null},${train})`;
      return res.status(201).json({ id: nid });
    }
    if (req.method === 'PATCH' && id) {
      const { feedback } = JSON.parse((await read(req)).toString());
      const [row] = await sql`SELECT verdict FROM chats WHERE id=${id} AND uid=${uid}`;
      if (!row) return res.status(404).json({ error: 'not found' });
      const v = row.verdict;
      const label = v && feedback === 'correct' ? v
        : v && feedback === 'wrong' ? (v === 'ai' ? 'real' : 'ai')
        : !v && ['ai', 'real'].includes(feedback) ? feedback : null;
      if (!label) return res.status(400).json({ error: 'bad feedback' });
      await sql`UPDATE chats SET label=${label}, feedback=${feedback} WHERE id=${id} AND uid=${uid}`;
      await learn(id, label);
      return res.json({ label, feedback });
    }
    if (req.method === 'DELETE') {
      // Izin latih aktif: data dilepas dari pengguna (anonim), bukan dihapus.
      const allow = req.headers['x-train'] === '1';
      const rows = id
        ? await sql`SELECT id,train FROM chats WHERE id=${id} AND uid=${uid}`
        : await sql`SELECT id,train FROM chats WHERE uid=${uid}`;
      const keep = rows.filter(r => allow && r.train).map(r => r.id);
      const drop = rows.filter(r => !(allow && r.train)).map(r => r.id);
      if (keep.length) {
        await images.updateMany({ _id: { $in: keep }, uid }, { $set: { uid: ANON } });
        await sql`UPDATE chats SET uid=${ANON}, name=NULL WHERE id = ANY(${keep}::uuid[]) AND uid=${uid}`;
      }
      if (drop.length) {
        await images.deleteMany({ _id: { $in: drop }, uid });
        await sql`DELETE FROM mesin_contoh WHERE id = ANY(${drop}::text[])`.catch(() => {});
        await sql`DELETE FROM chats WHERE id = ANY(${drop}::uuid[]) AND uid=${uid}`;
      }
      return res.json({ ok: true });
    }
    res.status(405).end();
  } catch (e) {
    console.error(e);
    res.status(e.code === 413 ? 413 : 500).json({ error: 'server' });
  }
}
