// SPDX-License-Identifier: AGPL-3.0-only
// Adapted from stashapp/CommunityScrapers scrapers/BellesaPlus/BellesaPlus.py and BellesaPlus.yml.
// Upstream commit: 1564334cf827c97e9d5c0a247823b6eedac444ca.
// Upstream sha256: BellesaPlus.py 95b57582a7ff3b071af726a5faf7a6e0c6a45a053423784276677c4d6deed840,
//                  BellesaPlus.yml ee8b41556845a21acc27b72e990b1f76c8fe30dcf6c4e80ddd15606220159c1c.
// Modified: native QuickJS port of the bellesa.co REST video API for scene URLs.
// Notes:
//   - Premium scenes answer HTTP 402 Payment Required with the metadata body; the
//     fetch bridge tolerates 402 when `allow_not_found` is set, so the body is read.
//   - The model has no free-form `urls` list, so the scene URL is stored as the
//     homepage and the numeric video id as catalog_number.
//   - The studio parent ("Bellesa") has no model field, so it is emitted as a
//     second production company.
import { item, json } from "@media/core";

const API_ORIGIN = "https://www.bellesa.co";
const HOSTS = ["bellesa.co", "www.bellesa.co", "bellesaplus.co", "www.bellesaplus.co"];

// Only Bellesa's own series: the API also carries redistributed studios.
const BELLESA_STUDIO_HANDLES = new Set([
  "bellesa-house",
  "bellesa-films",
  "bellesa-blind-date",
  "belle-says",
  "bellesa-house-party",
  "zero-to-hero",
]);

// Replace bellesa tags with stash tags (hyphens become spaces after mapping).
const TAG_REPLACEMENTS = {
  "penetration": "Vaginal Penetration",
  "dick-riding": "Riding",
  "porn for women": "Erotica",
  "sex": "Hardcore",
  "lesbian-rough": "Rough",
  "unscripted": "Gonzo",
  "partner-swapping": "Swapping",
  "masturbating": "Masturbation",
  "brunnette": "Brown Hair",
  "real couples": "Real Couple",
  "threesome fmf": "Threesome (BGG)",
  "sweaty sex": "Sweaty",
  "hot guy tattoos": "Tattoos",
  "tattos": "Tattoos",
  "girl girl": "Twosome (Lesbian)",
  "sidefuck": "Side Fuck",
  "hairpulling": "Hair Pulling",
  "gbg": "Threesome (BGG)",
  "gameshow": "Game Show",
  "male anal fingering": "Anal Fingering",
  "snowball": "Cum Swapping",
  "cumkiss": "Cum Kissing",
  "girl eats guys ass": "Rimming Him",
  "male rimjob": "Rimming Him",
  "sloppy": "Sloppy Blowjob",
  "bi": "Bisexual",
  "lesbian ass eating": "Rimming (Lesbian)",
  "fake breasts": "Fake Tits",
  "girl rims guy": "Rimming Him",
  "titty suck": "Breast Sucking",
  "light choking": "Choking",
  "nipple suck": "Nipple Play",
  "tall guy": "Tall Man",
};

// Tags with no stash equivalent.
const BAD_TAGS = new Set([
  "original",
  "hot guy",
  "hot girls",
  "bellesa",
  "bellesa houses",
  "bs", // belle says
  "bellesa original",
  "bh", // bellesa house
  "special",
  "zth", // zero to hero
  "z2h", // zero 2 hero
  "euro house", // bellesa euro house
]);

export const manifest = {
  id: "stash_bellesaplus", name: "BellesaPlus", version: "1.0.0",
  category: "adult", default_enabled: false,
  domains: HOSTS,
  capabilities: { media: ["url"] },
};

function host_of(url) {
  const match = /^[A-Za-z][A-Za-z0-9+.-]*:\/\/([^/?#]+)/.exec(String(url));
  return match ? match[1].toLowerCase().replace(/:\d+$/, "") : "";
}

function to_tags(raw, not_tags) {
  const out = [];
  for (const tag of String(raw ?? "").split(",")) {
    const lower = tag.toLowerCase();
    if (not_tags.has(lower)) continue;
    const name = (Object.prototype.hasOwnProperty.call(TAG_REPLACEMENTS, lower)
      ? TAG_REPLACEMENTS[lower]
      : tag).replace(/-/g, " ");
    if (name) out.push({ id: null, name });
  }
  return out;
}

function to_scene(video, url) {
  const provider = Array.isArray(video.content_provider) ? video.content_provider[0] : null;
  const studio_name = provider ? provider.name : "";
  const performers = (Array.isArray(video.performers) ? video.performers : [])
    .map(performer => performer && performer.name)
    .filter(Boolean);
  const posted = Number(video.posted_on);
  if (!studio_name || !Number.isFinite(posted)) return null;

  const extra = {
    media_type: "video",
    catalog_number: video.id == null ? null : String(video.id),
    release_date: new Date(posted * 1000).toISOString().slice(0, 10),
    genres: [],
    production_companies: [
      { id: null, name: studio_name, logo_path: null, origin_country: null },
      { id: null, name: "Bellesa", logo_path: null, origin_country: null },
    ],
    credits: {
      cast: performers.map((name, order) => ({ id: null, name, character: null, order, profile_path: null })),
      crew: [],
    },
  };
  if (video.description) extra.overview = video.description;
  if (video.image) extra.poster_path = video.image;
  if (video.duration) extra.runtime = Math.trunc(Number(video.duration));

  const not_tags = new Set(BAD_TAGS);
  not_tags.add(studio_name.toLowerCase());
  for (const name of performers) not_tags.add(name.toLowerCase());
  extra.genres = to_tags(video.tags || "", not_tags);

  return item(String(video.id), video.title, url, extra);
}

function scene_from_url(ctx, url) {
  const match = /\/videos?\/(\d+)/.exec(url);
  if (!match) throw new Error("URL 中未找到视频 ID");
  return json(ctx, `${API_ORIGIN}/api/rest/v1/videos/${match[1]}`, { allow_not_found: true })
    .then(data => {
      const video = (data && data.value) || data;
      if (!video || typeof video !== "object") throw new Error("上游返回了无效的视频数据");
      const access = video.access || {};
      if (Number(access.plus) !== 1 || Number(access.bellesa) === 1) {
        throw new Error("该视频来自免费 bellesa.co，而非 bellesaplus.co");
      }
      const provider = Array.isArray(video.content_provider) ? video.content_provider[0] : null;
      if (!provider || !BELLESA_STUDIO_HANDLES.has(provider.handle)) {
        throw new Error("该视频不属于 Bellesa 原创系列");
      }
      const scene = to_scene(video, url);
      if (!scene) throw new Error("未找到场景");
      return scene;
    });
}

export async function url(ctx) {
  const source = String(ctx.url || "");
  if (!HOSTS.includes(host_of(source))) throw new Error("不是受支持的站点");
  return scene_from_url(ctx, source);
}
