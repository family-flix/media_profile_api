// R18.dev (数据库) —— 数据来自 r18.dev 每周发布的 CC0 PostgreSQL dump。
// 通过宿主 __sql 桥接查询本地只读 PostgreSQL，而不是访问 r18.dev 在线接口。
// 需要设置 SQL_DATABASE_URL 并导入 dump（参见 docs/validation.md）。
// Limitations:
//   - 时长来自 dump 的 runtime_mins（分钟），转换为秒；缺失时为 null。
//   - 英文标题/简介使用 machine_translation 仅做标题/评论回退；演员、类别、
//     片商名称回退到 name_en 再回退日文。
import { cookie_config_schema, item, sql_query } from "@media/core";

export const manifest = {
  id: "r18dev", name: "R18.dev (数据库)", version: "1.2.0",
  category: "adult", domains: ["r18.dev"],
  default_enabled: false,
  capabilities: {
    media: ["search", "details", "url", "fragment"],
    performer: ["search", "details", "url", "works"],
  },
};
export { cookie_config_schema as config_schema };

const JAV_RE = /(3DSVR|T28|T38|CPZ69|D1|WVR|MBR|MMR|SRE|SRN|SVBD|[A-Z]{2,6})-?(\d{2,5}[A-Z]?)/i;

function first(rows) {
  return Array.isArray(rows) && rows.length ? rows[0] : null;
}

// Normalize a JAV code such as `ABP-123` → `ABP-123`; returns null when no code
// can be recognized.
function jav_code(text) {
  const match = JAV_RE.exec(String(text ?? ""));
  if (!match) return null;
  return (match[1] + "-" + match[2]).toUpperCase();
}

// Build the cover URL from the dump's `jacket_full_url`. Every service code
// (digital/mono/rental) is served from pics.dmm.co.jp; awsimgsrc.dmm.com/dig
// mirrors only some digital titles and 404s for mono, so it is not used. The
// stored path is the full-size `pl` jacket; its orientation (vertical cover or
// wide front+back spread) is a property of the DMM artwork and varies per title,
// so a single image is all this dump can provide.
function jacket(path) {
  if (!path) return null;
  let tail = String(path).replace(/^\/+/, "");
  if (!/\.(?:jpe?g|png|webp)$/i.test(tail)) tail += ".jpg";
  return "https://pics.dmm.co.jp/" + tail;
}

function homepage(content_id) {
  return "https://r18.dev/videos/vod/movies/detail/-/id=" + content_id + "/";
}

// The r18.dev actress page that lists a performer's works. The id is the
// derived_actress.id, which is also the `?id=` the site uses.
function actress_page_url(id) {
  return "https://r18.dev/videos/vod/movies/list/?id=" + id + "&type=actress";
}

// Actress portraits live on DMM's mono actor-image host; the dump only stores
// the bare filename (e.g. "misaki_nanami.jpg").
function actress_image(path) {
  if (!path) return null;
  return "https://awsimgsrc.dmm.com/dig/mono/actjpgs/" + String(path).replace(/^\/+/, "");
}

// Keep only `YYYY-MM-DD` prefixes (the dump stores a DATE column, but be
// tolerant of timestamps).
function day(value) {
  if (!value) return null;
  const text = String(value);
  return /^\d{4}-\d{2}-\d{2}/.test(text) ? text.slice(0, 10) : null;
}

// Resolve an r18/dmm URL or a bare JAV code/content id to a `content_id`.
function resolve_content_id(input) {
  const text = String(input ?? "").trim();
  let match = /[?&/]id=(\w+)/i.exec(text);
  if (match) return match[1].toLowerCase();
  match = /[?&/]cid=(\w+)/i.exec(text);
  if (match) return match[1].toLowerCase();
  const lowered = text.toLowerCase();
  // A bare content id (letters/digits/underscore, no separator) can be looked up
  // directly before treating it as a printed JAV code.
  if (/^[a-z0-9_]+$/.test(lowered)) {
    const hit = first(sql_query(
      "SELECT content_id FROM derived_video WHERE content_id=$1 LIMIT 1",
      [lowered],
    ));
    if (hit && hit.content_id) return hit.content_id;
  }
  const code = jav_code(text);
  if (code) {
    const hit = first(sql_query(
      "SELECT content_id FROM derived_video WHERE UPPER(dvd_id)=$1 ORDER BY dvd_id LIMIT 1",
      [code],
    ));
    if (hit && hit.content_id) return hit.content_id;
  }
  return lowered;
}

function scene_by_content_id(id) {
  const video = first(sql_query(
    `SELECT v.content_id, v.dvd_id, v.title_ja, v.title_en, tm.target_en AS title_mt,
       v.comment_ja, v.comment_en, cm.target_en AS comment_mt, v.release_date::text AS release_date,
       v.jacket_full_url, v.maker_id::text AS maker_id, v.label_id::text AS label_id, v.service_code, v.runtime_mins
     FROM derived_video v
     LEFT JOIN machine_translation tm ON tm.source_ja = v.title_ja
     LEFT JOIN machine_translation cm ON cm.source_ja = v.comment_ja
     WHERE v.content_id = $1 ORDER BY v.dvd_id NULLS LAST, v.service_code LIMIT 1`,
    [id],
  ));
  if (!video) throw new Error("r18.dev 数据库中未找到该作品");
  const title = video.title_en || video.title_mt || video.title_ja;
  if (!title) throw new Error("r18.dev 数据库中该作品缺少标题");
  const overview = video.comment_en || video.comment_mt || video.comment_ja;

  const actresses = sql_query(
    `SELECT A.id, A.name_kanji, A.name_romaji, A.image_url FROM derived_video_actress VA
     LEFT JOIN derived_actress A ON VA.actress_id=A.id
     WHERE VA.content_id=$1 ORDER BY VA.ordinality ASC`,
    [id],
  );
  const directors = sql_query(
    `SELECT D.name_kanji, D.name_romaji FROM derived_video_director VD
     LEFT JOIN derived_director D ON VD.director_id=D.id
     WHERE VD.content_id=$1 ORDER BY D.name_romaji NULLS LAST, D.name_kanji NULLS LAST`,
    [id],
  );
  const categories = sql_query(
    `SELECT C.name_ja, C.name_en FROM derived_video_category VC
     LEFT JOIN derived_category C ON VC.category_id=C.id
     WHERE VC.content_id=$1 ORDER BY C.name_en NULLS LAST, C.name_ja NULLS LAST`,
    [id],
  );

  const studios = [];
  if (video.maker_id) {
    const maker = first(sql_query(
      "SELECT name_ja, name_en FROM derived_maker WHERE id::text=$1",
      [video.maker_id],
    ));
    const name = maker && (maker.name_en || maker.name_ja);
    if (name) studios.push(name);
  }
  if (video.label_id) {
    const label = first(sql_query(
      "SELECT name_ja, name_en FROM derived_label WHERE id::text=$1",
      [video.label_id],
    ));
    const name = label && (label.name_en || label.name_ja);
    if (name && !studios.includes(name)) studios.push(name);
  }

  const genres = (categories || [])
    .map(category => category.name_en || category.name_ja)
    .filter(Boolean)
    .map(name => ({ id: null, name }));

  const cast = [];
  for (const actress of actresses || []) {
    const name = actress.name_romaji || actress.name_kanji;
    if (!name) continue;
    cast.push({
      id: actress.id != null ? String(actress.id) : null,
      name,
      order: cast.length,
      character: null,
      profile_path: actress_image(actress.image_url),
    });
  }
  const crew = (directors || [])
    .map(director => director.name_romaji || director.name_kanji)
    .filter(Boolean)
    .map(name => ({ id: null, name, job: "Director", department: "Directing", profile_path: null }));

  const release_date = day(video.release_date);
  return item(id, title, homepage(id), {
    media_type: "movie",
    original_title: video.title_ja || null,
    overview,
    release_date,
    catalog_number: video.dvd_id || null,
    poster_path: jacket(video.jacket_full_url),
    // The dump stores one wide jacket per title; the SAME image is exposed as the
    // backdrop so the detail view can show the full front+back spread while the
    // poster slot crops to the front cover.
    backdrop_path: jacket(video.jacket_full_url),
    genres,
    production_companies: studios.map(name => ({ id: null, name, logo_path: null, origin_country: null })),
    credits: { cast, crew },
    runtime: video.runtime_mins ? video.runtime_mins * 60 : null,
  });
}

// Normalize a printed code to the form the indexed lookups compare against:
// "IPX-359" / "ipx359" → "ipx359".
function code_key(keyword) {
  const code = jav_code(keyword);
  return code ? code.replace(/-/g, "").toLowerCase() : null;
}

// The dump stores the same physical title several times: a `digital` service
// row (English + Japanese titles) and a `mono`/`rental` row (Japanese title
// only). They share a `dvd_id` (e.g. IPX-359) but have different `content_id`s,
// so deduping by content_id alone returns two hits — one English, one Japanese
// — for the same work.
//
// dvd_id on its own is NOT unique (unrelated works can reuse one code, e.g.
// SS-012 has seven distinct titles). The variants of one work share both
// dvd_id and title_ja, so group on the pair and fall back to content_id when
// either is missing.
function work_key(row) {
  const dvd = String(row.dvd_id ?? "").toUpperCase().replace(/[^A-Z0-9]/g, "");
  const title = String(row.title_ja ?? "").trim();
  return dvd && title ? dvd + "|" + title : "content:" + String(row.content_id ?? "");
}

// The search query carries a BCP-47-ish `language` tag (default `en-US`). The
// dump only holds Japanese and English names, so `ja*` selects the Japanese
// name and anything else prefers English, each falling back to the other.
function prefers_japanese(language) {
  return /^ja(?:-|$)/i.test(String(language ?? "").trim());
}

// Prefer the digital row (vertical front cover) as the canonical identity when
// merging the digital/mono pair.
const SERVICE_PRIORITY = { digital: 0, mono: 1 };
function representative(group) {
  return group
    .slice()
    .sort((a, b) => (SERVICE_PRIORITY[a.service_code] ?? 2) - (SERVICE_PRIORITY[b.service_code] ?? 2))[0];
}

// One display name (`name`) chosen by language plus the true original name
// (`original_name`, the Japanese title when available).
function merged_names(group, language) {
  const original = group.map(row => String(row.title_ja ?? "").trim()).find(Boolean) || null;
  const english = group.map(row => String(row.title_en ?? "").trim()).find(Boolean) || null;
  const name = prefers_japanese(language) ? original || english : english || original;
  return { name, original: original || name };
}

export function search(ctx) {
  const keyword = String(ctx.keyword ?? "").trim();
  if (!keyword) return [];
  const page = Number(ctx.page) > 0 ? Number(ctx.page) : 1;
  const language = String(ctx.language ?? "en-US");
  // A work can contribute two rows (digital + mono), so over-fetch to still fill
  // a 20-item page after grouping.
  const limit = Math.min(page * 40, 600);
  // A JAV code (e.g. `IPX-359`) matches the indexed expressions
  // `lower(replace(dvd_id,'-',''))` and `lower(content_id)` exactly, so this
  // becomes a bitmap index scan instead of a full scan of the ~2M-row table.
  // Anything that is not a recognisable code falls back to a title substring
  // search (which the pg_trgm GIN indexes accelerate).
  const code = code_key(keyword);
  const rows = code
    ? sql_query(
        `SELECT content_id, dvd_id, title_ja, title_en, release_date::text AS release_date,
           jacket_full_url, service_code
         FROM derived_video
         WHERE lower(replace(dvd_id,'-','')) = $1 OR lower(content_id) = $1
         ORDER BY release_date DESC NULLS LAST LIMIT $2`,
        [code, limit],
      )
    : sql_query(
        `SELECT content_id, dvd_id, title_ja, title_en, release_date::text AS release_date,
           jacket_full_url, service_code
         FROM derived_video
         WHERE (title_ja ILIKE $1 OR title_en ILIKE $1)
         ORDER BY release_date DESC NULLS LAST LIMIT $2`,
        ["%" + keyword + "%", limit],
      );
  const groups = new Map();
  for (const row of rows || []) {
    const key = work_key(row);
    if (!groups.has(key)) groups.set(key, []);
    groups.get(key).push(row);
  }
  const start = (page - 1) * 20;
  const out = [];
  for (const group of Array.from(groups.values()).slice(start, start + 20)) {
    const row = representative(group);
    const names = merged_names(group, language);
    if (!names.name) continue;
    const release_date = day(row.release_date)
      || day(group.map(entry => entry.release_date).find(Boolean));
    out.push(item(row.content_id, names.name, homepage(row.content_id), {
      media_type: "movie",
      original_title: names.original,
      poster_path: jacket(row.jacket_full_url)
        || jacket(group.map(entry => entry.jacket_full_url).find(Boolean)),
      release_date,
      catalog_number: row.dvd_id || null,
      year: release_date ? Number(release_date.slice(0, 4)) : null,
    }));
  }
  return out;
}

export function details(ctx) {
  return scene_by_content_id(resolve_content_id(ctx.id));
}

export function url(ctx) {
  return scene_by_content_id(resolve_content_id(ctx.url));
}

export function fragment(ctx) {
  const code = ctx.catalog_number || jav_code(ctx.title) || jav_code(ctx.filename);
  if (!code) throw new Error("无法从片段信息中识别 JAV 番号");
  return scene_by_content_id(resolve_content_id(code));
}

// Resolve a performer input (numeric derived_actress.id or a name) to an
// actress id. Returns null when nothing matches.
function resolve_actress_id(input) {
  const text = String(input ?? "").trim();
  if (!text) return null;
  if (/^\d+$/.test(text)) return Number(text);
  const hit = first(sql_query(
    `SELECT id FROM derived_actress
     WHERE name_kanji=$1 OR name_kana=$1 OR name_romaji ILIKE $1
     ORDER BY id LIMIT 1`,
    [text],
  ));
  return hit ? hit.id : null;
}

// Map one derived_actress row to the performer summary shape shared by search
// and details. Returns null when the row has no usable name.
function actress_summary(row) {
  const name = row.name_romaji || row.name_kanji || row.name_kana;
  if (!name) return null;
  const aliases = [row.name_kanji, row.name_kana, row.name_romaji].filter(
    (value, index, all) => value && value !== name && all.indexOf(value) === index,
  );
  return {
    id: String(row.id),
    name,
    disambiguation: null,
    aliases,
    urls: [actress_page_url(row.id)],
    image: actress_image(row.image_url),
    gender: null,
    birth_date: null,
    death_date: null,
    ethnicity: null,
    country: null,
    eye_color: null,
    hair_color: null,
    height: null,
    weight: null,
    measurements: null,
    tattoos: null,
    piercings: null,
    overview: null,
  };
}

export function performer_search(ctx) {
  const keyword = String(ctx.keyword ?? "").trim();
  if (!keyword) return [];
  const page = Number(ctx.page) > 0 ? Number(ctx.page) : 1;
  const rows = sql_query(
    `SELECT id, name_romaji, name_kanji, name_kana, image_url
     FROM derived_actress
     WHERE name_kanji ILIKE $1 OR name_romaji ILIKE $1 OR name_kana ILIKE $1
     ORDER BY (CASE WHEN name_romaji ILIKE $2 THEN 0 ELSE 1 END), id
     LIMIT 20 OFFSET $3`,
    ["%" + keyword + "%", keyword + "%", (page - 1) * 20],
  );
  const out = [];
  for (const row of rows || []) {
    const summary = actress_summary(row);
    if (summary) out.push(summary);
  }
  return out;
}

// Lists a performer's media, newest first, 20 per page.
function works_page(actress_id, page) {
  const rows = sql_query(
    `SELECT v.content_id, v.dvd_id, v.title_ja, v.title_en,
       v.release_date::text AS release_date, v.jacket_full_url, v.service_code
     FROM derived_video_actress va
     JOIN derived_video v ON v.content_id = va.content_id
     WHERE va.actress_id::bigint = $1
     ORDER BY COALESCE(va.release_date, v.release_date) DESC NULLS LAST, v.content_id DESC
     LIMIT $2 OFFSET $3`,
    [actress_id, 20, (page - 1) * 20],
  );
  const out = [];
  for (const row of rows || []) {
    const title = row.title_en || row.title_ja;
    if (!title) continue;
    const release_date = day(row.release_date);
    out.push(item(row.content_id, title, homepage(row.content_id), {
      media_type: "movie",
      poster_path: jacket(row.jacket_full_url),
      release_date,
      catalog_number: row.dvd_id || null,
      year: release_date ? Number(release_date.slice(0, 4)) : null,
    }));
  }
  return out;
}

export function performer_works(ctx) {
  const actress_id = resolve_actress_id(ctx.id);
  if (!actress_id) return [];
  const page = Number(ctx.page) > 0 ? Math.min(Number(ctx.page), 50) : 1;
  return works_page(actress_id, page);
}

// Performer details include basic actress metadata plus the newest page of
// associated works (`works`, 20 items); use performer.works for paging further.
export function performer_details(ctx) {
  const actress_id = resolve_actress_id(ctx.id);
  if (!actress_id) throw new Error("r18.dev 数据库中未找到该演员");
  const row = first(sql_query(
    "SELECT id, name_romaji, name_kanji, name_kana, image_url FROM derived_actress WHERE id::bigint=$1 LIMIT 1",
    [actress_id],
  ));
  if (!row) throw new Error("r18.dev 数据库中未找到该演员");
  const summary = actress_summary(row);
  if (!summary) throw new Error("r18.dev 数据库中该演员缺少姓名");
  return { ...summary, works: works_page(actress_id, 1), warnings: [] };
}

// Actress page URLs look like
//    https://r18.dev/videos/vod/movies/list/?id=1041833&type=actress
export function performer_url(ctx) {
  const match = /[?&]id=(\d+)/.exec(String(ctx.url ?? ""));
  if (!match) throw new Error("无法从链接中识别演员 ID");
  return performer_details({ id: match[1] });
}
