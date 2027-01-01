# ouwds
1. Upload folder ini ke GitHub, import di Vercel.
2. Environment Variables: DATABASE_URL (Neon), MONGODB_URI (MongoDB Atlas).
3. Deploy. Tabel dibuat otomatis.
4. Model dipasang di lib/model.js.
Data latih: baris di tabel chats dengan train = true dan label tidak kosong; gambarnya di MongoDB ouwds.images (_id = id).

## Pembuat
Dibuat oleh [Misyi](https://misyi.my.id).

## Lisensi
Apache 2.0. Hak cipta 2026 Faqih Musyaffa (Misyi).

## Mesin
Fungsi Rust `api/mesin.rs` menjalankan model `.owd` (bobot Apache 2.0, dilatih dari nol; lihat NOTICE) dan belajar dari umpan balik.
