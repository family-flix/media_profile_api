// SPDX-License-Identifier: AGPL-3.0-only
// Adapted from stashapp/CommunityScrapers scrapers/NastyClub/NastyClub.py and NastyClub.yml.
// Upstream commit: 1564334cf827c97e9d5c0a247823b6eedac444ca.
// Upstream sha256: NastyClub.py aab9a322d7f89231ec4d768cb7c9f8a9cfba704d889888c24454a3f3eca5635b,
//                 NastyClub.yml 6f86e4bfa25aaa3df7deb074dd1e70569a9c5b6442d64bfd7138106c5bbbddd4.
// Modified: native QuickJS port of the CSV-feed scraper (url/search/fragment).
// Notes (limitations):
//   - Upstream caches each `/api/feed` for 600s on disk. The sandbox has no
//     filesystem, so feeds are memoized per invocation only; every operation
//     re-fetches them from the live site.
//   - `difflib.SequenceMatcher.ratio()` is reimplemented as the Ratcliff/Obershelp
//     ratio (2*M/T) without junk heuristics; titles are far below the length at
//     which Python's autojunk heuristic kicks in.
//   - `sceneByFragment` accepts only a title (this service forwards no URLs), so
//     the URL branch of the upstream fragment handler is not ported.
import { clean, http, item, xpath, xpath_text } from "@media/core";

const NETWORK = "Nasty Club";
const HUB = "nastyclub.com";
// Every domain renders every scene, so the URL's host does not identify the
// channel; each channel's own feed lists exactly its own scene IDs.
const CHANNELS = {
  "bangvan.com": "BangVan",
  "cuckold.xxx": "Cuckold XXX",
  "homemade.xxx": "Homemade XXX",
  "mature.club": "Mature Club",
  "pickup.club": "Pickup Club",
};
// nasty.club appears in the .yml URL list but is not a channel.
const ACCEPTED = new Set([HUB, "nasty.club", ...Object.keys(CHANNELS)]);
const DOMAINS = Array.from(new Set(Array.from(ACCEPTED).flatMap(host => [host, `www.${host}`])));
const FEED_FIELDS = [
  "id",
  "link",
  "title",
  "description",
  "tags",
  "performers",
  "duration",
  "date",
  "image",
  "extra",
];

export const manifest = {
  id: "stash_nastyclub", name: "Nasty Club", version: "1.0.0",
  category: "adult", default_enabled: false,
  domains: DOMAINS,
  capabilities: { media: ["search", "url", "fragment"] },
};

function host_of(url) {
  const match = /^[A-Za-z][A-Za-z0-9+.-]*:\/\/([^/?#]+)/.exec(String(url));
  return match ? match[1].toLowerCase().replace(/^www\./, "").replace(/:\d+$/, "") : "";
}

function slug_from_url(url) {
  const match = /\/video\/([^/?#]+)/.exec(String(url));
  return match ? match[1] : null;
}

// Minimal RFC-4180 CSV reader: handles quoted fields with embedded commas,
// newlines and doubled quotes (the feeds are otherwise plain).
function parse_csv(text) {
  const rows = [];
  let row = [];
  let field = "";
  let in_quotes = false;
  const source = String(text ?? "");
  for (let i = 0; i < source.length; i++) {
    const ch = source[i];
    if (in_quotes) {
      if (ch === '"') {
        if (source[i + 1] === '"') { field += '"'; i++; }
        else in_quotes = false;
      } else field += ch;
    } else if (ch === '"') {
      in_quotes = true;
    } else if (ch === ",") {
      row.push(field); field = "";
    } else if (ch === "\n") {
      row.push(field); rows.push(row); row = []; field = "";
    } else if (ch !== "\r") {
      field += ch;
    }
  }
  if (field !== "" || row.length) { row.push(field); rows.push(row); }
  return rows;
}

function parse_feed(text) {
  return parse_csv(text)
    .filter(columns => columns.some(value => String(value).trim() !== ""))
    .map(columns => {
      const record = {};
      FEED_FIELDS.forEach((name, index) => { record[name] = columns[index] ?? ""; });
      return record;
    });
}

function make_feeds(ctx) {
  const cache = new Map();
  return function feed(domain) {
    if (!cache.has(domain)) {
      const request = http(ctx, `https://${domain}/api/feed`)
        .then(parse_feed)
        .catch(() => []);
      cache.set(domain, request);
    }
    return cache.get(domain);
  };
}

async function channel_of(feed, scene_id, preferred) {
  // Preferred = the URL's own host; the sort is stable so it is checked first.
  const domains = Object.keys(CHANNELS).sort(
    (a, b) => (a !== preferred ? 1 : 0) - (b !== preferred ? 1 : 0),
  );
  for (const domain of domains) {
    const rows = await feed(domain);
    if (rows.some(row => row.id === scene_id)) return domain;
  }
  return null;
}

function split(value) {
  return String(value ?? "")
    .split(",")
    .map(part => part.trim())
    .filter(Boolean);
}

// Ratcliff/Obershelp matching-block sum, mirroring difflib.SequenceMatcher.
function longest_match(a, alo, ahi, b, blo, bhi) {
  let best = [alo, blo, 0];
  let previous = new Array(bhi - blo + 1).fill(0);
  for (let i = alo; i < ahi; i++) {
    const current = new Array(bhi - blo + 1).fill(0);
    for (let j = blo; j < bhi; j++) {
      if (a[i] === b[j]) {
        const size = (j - blo === 0 ? 0 : previous[j - blo - 1]) + 1;
        current[j - blo] = size;
        if (size > best[2]) best = [i - size + 1, j - size + 1, size];
      }
    }
    previous = current;
  }
  return best;
}

function match_sum(a, alo, ahi, b, blo, bhi) {
  const [i, j, size] = longest_match(a, alo, ahi, b, blo, bhi);
  if (size === 0) return 0;
  return size
    + match_sum(a, alo, i, b, blo, j)
    + match_sum(a, i + size, ahi, b, j + size, bhi);
}

function similarity(query, title) {
  const a = String(query ?? "").toLowerCase();
  const b = String(title ?? "").toLowerCase();
  const total = a.length + b.length;
  if (total === 0) return 1;
  return (2 * match_sum(a, 0, a.length, b, 0, b.length)) / total;
}

function scene_item(scene) {
  const companies = [];
  if (scene.studio) {
    companies.push({ id: null, name: scene.studio, logo_path: null, origin_country: null });
    if (scene.studio !== NETWORK) {
      companies.push({ id: null, name: NETWORK, logo_path: null, origin_country: null });
    }
  }
  return item(scene.homepage, scene.title, scene.homepage, {
    media_type: "video",
    overview: scene.details || null,
    release_date: scene.date || null,
    poster_path: scene.image || null,
    runtime: scene.duration == null ? null : scene.duration,
    genres: scene.tags.map(name => ({ id: null, name })),
    production_companies: companies,
    credits: {
      cast: scene.performers.map((name, order) => ({
        id: null, name, character: null, order, profile_path: null,
      })),
      crew: [],
    },
  });
}

function to_scraped_scene(row, channel) {
  const slug = String(row.link ?? "").split("/").pop();
  const title = String(row.title ?? "").trim();
  if (!title) return null;
  const duration = /^\d+$/.test(String(row.duration ?? "").trim()) ? Number(row.duration) : null;
  return scene_item({
    homepage: `https://${channel || HUB}/video/${slug}`,
    title,
    details: String(row.description ?? "").trim(),
    date: String(row.date ?? "").slice(0, 10),
    duration,
    image: String(row.image ?? "").trim(),
    tags: split(row.tags),
    performers: split(row.performers),
    studio: channel ? CHANNELS[channel] : NETWORK,
  });
}

async function scene_from_page(ctx, url) {
  const text = await http(ctx, url, { allow_not_found: true }).catch(() => null);
  if (!text) return null;
  const title = xpath_text(text, '//div[contains(@class,"tab-title")]');
  if (!title) return null;
  const studio = CHANNELS[host_of(url)] || null;
  const nodes = xpath(text, '//div[contains(@class,"up_description")]');
  const description = nodes.length ? String(nodes[0].text || "") : "";
  const details = description.trim()
    .split(/\n/)
    .map(line => line.split(/\s+/).filter(Boolean).join(" "))
    .join("\n");
  const image = xpath_text(text, '//video[@id="video-player"]/@poster');
  const performers = xpath(text, '//div[contains(@class,"up_starring")]/a')
    .map(anchor => String(anchor.text || "").trim())
    .filter(Boolean);
  return scene_item({
    homepage: url, title, details, date: "",
    duration: null, image, tags: [], performers, studio,
  });
}

async function scene_from_url(ctx, feed, url, slug) {
  const rows = await feed(HUB);
  const row = rows.find(candidate => String(candidate.link).endsWith(`/video/${slug}`));
  if (row) {
    const channel = await channel_of(feed, row.id, host_of(url));
    return to_scraped_scene(row, channel);
  }
  // Scenes missing from the feed only have whatever their page exposes.
  return scene_from_page(ctx, url);
}

export async function search(ctx) {
  const keyword = String(ctx.keyword || "").trim();
  if (!keyword) return [];
  const feed = make_feeds(ctx);
  const rows = await feed(HUB);
  const query = keyword.toLowerCase();
  const scored = rows.map(row => ({ row, score: similarity(keyword, row.title) }));
  scored.sort((left, right) => left.score - right.score);
  const matches = [];
  for (let index = scored.length - 1; index >= 0 && matches.length < 10; index--) {
    const { row, score } = scored[index];
    if (String(row.title).toLowerCase().includes(query) || score > 0.5) matches.push(row);
  }
  const scenes = [];
  for (const row of matches) {
    const channel = await channel_of(feed, row.id, "");
    const scene = to_scraped_scene(row, channel);
    if (scene) scenes.push(scene);
  }
  return scenes;
}

export async function url(ctx) {
  const source = String(ctx.url || "");
  if (!ACCEPTED.has(host_of(source))) throw new Error("不是受支持的站点");
  const slug = slug_from_url(source);
  if (!slug) throw new Error("无法从链接识别场景");
  const feed = make_feeds(ctx);
  const scene = await scene_from_url(ctx, feed, source, slug);
  if (!scene) throw new Error("未找到场景");
  return scene;
}

export async function fragment(ctx) {
  const title = String(ctx.title || ctx.filename || "").trim();
  if (!title) throw new Error("片段缺少标题");
  const feed = make_feeds(ctx);
  const rows = await feed(HUB);
  let best = null;
  let best_score = -1;
  for (const row of rows) {
    const score = similarity(title, row.title);
    if (score > best_score) { best_score = score; best = row; }
  }
  if (!best || best_score < 0.9) throw new Error("未找到匹配的场景");
  const channel = await channel_of(feed, best.id, "");
  const scene = to_scraped_scene(best, channel);
  if (!scene) throw new Error("未找到匹配的场景");
  return scene;
}
