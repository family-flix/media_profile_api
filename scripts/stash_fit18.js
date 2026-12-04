// SPDX-License-Identifier: AGPL-3.0-only
// Adapted from stashapp/CommunityScrapers scrapers/Fit18/Fit18.py and Fit18.yml.
// Upstream commit: 1564334cf827c97e9d5c0a247823b6eedac444ca.
// Upstream sha256: Fit18.py 3570c5fa97463987ad19502e071b91f4fd2002cd77b907d8933c5d304b677e1c,
//                 Fit18.yml f0490827980e7082ed2877f7c0ed35a1ffc0035d9e3efcfb1155c35b3d3c44a2.
// Modified: native QuickJS port. The Fit18 JSON API and the Thicc18 GraphQL
// endpoint go through the controlled fetch bridge; the Thicc18 model page uses
// the XPath bridge. No slug search is offered upstream, so only URL lookups are
// implemented.
// Notes (limitations):
//   - The media model represents cast members by name only, so the model URLs
//     attached to scene performers upstream are dropped (the performer URL
//     operation still returns them).
//   - The media overview collapses the rich-text paragraph breaks into spaces.
//   - Performer tags have no field in the performer model and are dropped.
import { clean, http, item, query, xpath_text } from "@media/core";

const FIT18 = "https://fit18.com";
const THICC18 = "https://thicc18.com";
const THICC18_API = "https://thicc18.team18media.app/graphql";
const THICC18_API_KEY = "0e36c7e9-8cb7-4fa1-9454-adbc2bad15f0";
const UA = "stash-scraper/1.0";
const THICC18_VIDEO_QUERY = "query FindVideo($videoId: ID!) { video { find(input: { videoId: $videoId }) { result { title duration description { short long } talent { talent { name } } } } } }";

export const manifest = {
  id: "stash_fit18", name: "Fit18", version: "1.0.0",
  category: "adult", default_enabled: false,
  domains: ["fit18.com", "www.fit18.com", "thicc18.com", "www.thicc18.com", "thicc18.team18media.app"],
  capabilities: { media: ["url"], performer: ["url"] },
};

function host_of(url) {
  const match = /^[A-Za-z][A-Za-z0-9+.-]*:\/\/([^/?#]+)/.exec(String(url));
  return match ? match[1].toLowerCase().replace(/:\d+$/, "").replace(/^www\./, "") : "";
}

function path_of(url) {
  const match = /^[A-Za-z][A-Za-z0-9+.-]*:\/\/[^/?#]*(\/[^?#]*)?/.exec(String(url));
  const path = (match && match[1]) || "";
  return path.replace(/^\/+|\/+$/g, "").split("/").filter(Boolean).map(part => {
    try { return decodeURIComponent(part); } catch { return part; }
  });
}

function largest_jpeg(media) {
  const sizes = media && media.signedUrls && media.signedUrls.jpeg;
  if (!Array.isArray(sizes) || !sizes.length) return null;
  let best = null;
  for (const size of sizes) {
    if (size && typeof size.width === "number" && (!best || size.width > best.width)) best = size;
  }
  return best && best.url ? clean(best.url) : null;
}

function rich_text(blocks) {
  if (!Array.isArray(blocks)) return "";
  return blocks.map(block => {
    const children = (block && block.children) || [];
    return children.map(child => String((child && child.text) || "")).join("");
  }).join("\n\n");
}

async function fit18_api(ctx, endpoint, options) {
  const url = `${FIT18}/api/${endpoint}?${query({ options: JSON.stringify(options) })}`;
  const text = await http(ctx, url, { headers: { "User-Agent": UA } });
  let body;
  try { body = JSON.parse(text); } catch { throw new Error("Fit18 API 未返回 JSON"); }
  const rows = body && body.data && body.data.data;
  return Array.isArray(rows) ? rows : [];
}

async function fit18_by_slug(ctx, endpoint, slug) {
  const hits = await fit18_api(ctx, endpoint, { filters: { slug: { $eq: slug } } });
  return hits.length ? hits[0] : null;
}

function scene_performer(name, order) {
  return { id: null, name: clean(name), character: null, order, profile_path: null };
}

async function fit18_scene(ctx, slug) {
  const video = await fit18_by_slug(ctx, "videos", slug);
  if (!video) throw new Error(`未找到 Fit18 影片 '${slug}'`);
  const url = `${FIT18}/video/${video.slug || slug}`;
  const overview = rich_text(video.description);
  const models = Array.isArray(video.models) ? video.models : [];
  const names = [];
  for (const model of models) {
    if (!model || !model.name) continue;
    names.push(scene_performer(model.name, names.length));
  }
  const tags = Array.isArray(video.tags) ? video.tags : [];
  const extra = {
    media_type: "video",
    overview: overview || null,
    release_date: typeof video.release === "string" ? video.release.slice(0, 10) : null,
    runtime: typeof video.length === "number" ? video.length : null,
    poster_path: largest_jpeg(video.poster),
    genres: tags.filter(tag => tag && tag.name).map(tag => ({ id: null, name: clean(tag.name) })),
    production_companies: [{ id: null, name: "Fit18", logo_path: null, origin_country: null }],
    credits: { cast: names, crew: [] },
  };
  return item(url, video.title, url, extra);
}

async function fit18_performer(ctx, slug) {
  const model = await fit18_by_slug(ctx, "models", slug);
  if (!model) throw new Error(`未找到 Fit18 模特 '${slug}'`);
  const canonical = `${FIT18}/model/${model.slug || slug}`;
  const aliases = Array.isArray(model.aliases) ? model.aliases.map(alias => clean(alias)).filter(Boolean) : [];
  let height = model.height;
  if (height == null) {
    const match = /Height:\s*(\d+)/.exec(rich_text(model.description));
    if (match) height = match[1];
  }
  const measurements = model.cup && model.waist && model.hips
    ? `${clean(model.cup)}-${clean(model.waist)}-${clean(model.hips)}`
    : null;
  return {
    id: canonical,
    name: clean(model.name),
    gender: "female",
    aliases,
    urls: [canonical],
    image: largest_jpeg(model.portrait),
    height: height == null ? null : Number(height),
    weight: model.weight == null ? null : Number(model.weight),
    measurements,
  };
}

async function thicc18_scene(ctx, video_id, url) {
  const body = JSON.stringify({ query: THICC18_VIDEO_QUERY, variables: { videoId: video_id } });
  const text = await http(ctx, THICC18_API, {
    method: "POST",
    headers: {
      "Content-Type": "application/json",
      "argonath-api-key": THICC18_API_KEY,
      Origin: THICC18,
      Referer: THICC18,
      "User-Agent": UA,
    },
    body,
  });
  let body_json;
  try { body_json = JSON.parse(text); } catch { throw new Error("Thicc18 API 未返回 JSON"); }
  const video = body_json && body_json.data && body_json.data.video && body_json.data.video.find
    ? body_json.data.video.find.result : null;
  if (!video) throw new Error(`未找到 Thicc18 影片 '${video_id}'`);
  const description = video.description || {};
  let overview = description.long || description.short || "";
  overview = String(overview).replace(/ +/g, " ").replace(/^In 60FPS\.\s*/, "");
  const talent = Array.isArray(video.talent) ? video.talent : [];
  const cast = talent
    .filter(entry => entry && entry.talent && entry.talent.name)
    .map((entry, order) => scene_performer(entry.talent.name, order));
  const extra = {
    media_type: "video",
    overview: overview || null,
    release_date: null,
    runtime: typeof video.duration === "number" ? video.duration : null,
    poster_path: null,
    genres: [],
    production_companies: [{ id: null, name: "Thicc18", logo_path: null, origin_country: null }],
    credits: { cast, crew: [] },
  };
  return item(url, video.title, url, extra);
}

async function thicc18_performer(ctx, url) {
  const page = await http(ctx, url);
  const info = "//div[@class='card info']";
  const name = xpath_text(page, `${info}/h1`);
  if (!name) throw new Error("未找到 Thicc18 模特姓名");
  const pick = sub => clean(xpath_text(page, `${info}/div[h3='${sub}']/h4`));
  const height_text = pick("Height").replace(/cm/gi, "");
  const weight_text = pick("Weight").replace(/kg/gi, "");
  return {
    id: url,
    name,
    gender: "female",
    urls: [url],
    height: /^\d+$/.test(height_text) ? Number(height_text) : null,
    weight: /^\d+$/.test(weight_text) ? Number(weight_text) : null,
    measurements: pick("Measurements") || null,
  };
}

export async function url(ctx) {
  const source = String(ctx.url || "");
  const host = host_of(source);
  const segments = path_of(source);
  if (host === "fit18.com" && segments[0] === "video" && segments.length === 2) {
    return fit18_scene(ctx, segments[1]);
  }
  if (host === "thicc18.com" && segments[0] === "videos" && segments.length === 2) {
    return thicc18_scene(ctx, segments[1], source);
  }
  throw new Error("不是受支持的影片链接");
}

export async function performer_url(ctx) {
  const source = String(ctx.url || "");
  const host = host_of(source);
  const segments = path_of(source);
  if (host === "fit18.com" && (segments[0] === "model" || segments[0] === "models") && segments.length === 2) {
    return fit18_performer(ctx, segments[1]);
  }
  if (host === "thicc18.com" && segments[0] === "models" && segments.length === 2) {
    return thicc18_performer(ctx, source);
  }
  throw new Error("不是受支持的模特链接");
}
