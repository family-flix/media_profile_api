// SPDX-License-Identifier: AGPL-3.0-only
// Adapted from stashapp/CommunityScrapers scrapers/MarsMedia/MarsMedia.py and MarsMedia.yml.
// Upstream commit: 1564334cf827c97e9d5c0a247823b6eedac444ca.
// Upstream sha256: MarsMedia.py 1937e4356036ec08fbaf8327a6feaa4652ec8469d3d2205ea8853156e06b1418,
//                 MarsMedia.yml df2171ea4558eea47e63c6b5619fcf7946fef3537a2501654e8241bb0d529f06.
// Modified: native QuickJS port of the shared NATS JSON tour API for scene
// (url/search/fragment), gallery (url) and performer (search/url).
// Notes (limitations):
//   - `cache_to_disk` decoration is replaced by a per-invocation memo; there is no
//     cross-request disk cache in the sandbox.
//   - `fragment.urls` (scene/performer fragment URL path) is not available: this
//     service's fragment input has no URL, so scene fragments match on title only
//     (upstream additionally required the date) and performer fragments are not
//     offered (no `name` in the fragment input).
//   - `ScrapedGallery` has no image field upstream (the cover is only logged); the
//     gallery model here has an `image` field, so the cover is kept.
//   - groupByURL is out of scope for this service.
import { clean, dig, item, json } from "@media/core";

const NATS_URL = "https://nats.mygaycash.com";
const NETWORK = "Mars Media";

const NETWORK_STUDIOS = new Set([
  "Bareback That Hole",
  "Bear Films",
  "Daddy on Twink",
  "Hairy and Raw",
  "Hard Brit Lads",
  "Southern Strokes",
  "Touch That Boy",
  "Twinks in Shorts",
]);

const CONFIG = {
  barebackcumpigs: { cms_area_id: "1fa10fa0-ddb8-418a-8ed1-f621f19f621c", studio_name: "Bareback That Hole" },
  barebackthathole: { cms_area_id: "b1f1d230-6030-4efd-bcfb-f30650c7675c", studio_name: "Bareback That Hole" },
  bearfilms: { cms_area_id: "30e1a84e-91f7-436c-bb1b-d51a8bb521c6", studio_name: "Bear Films" },
  breedmeraw: { cms_area_id: "e87b32a4-3edf-4c4b-97ee-4fefc2a88a34", studio_name: "Breed Me Raw" },
  bringmeaboy: { cms_area_id: "6b3ea9d2-0364-4d1b-99f4-9949cca65a59", studio_name: "Bring Me A Boy" },
  bulldogpit: { cms_area_id: "b3981bf3-f23d-44ee-9b9e-5552618d460e", studio_name: "Southern Strokes" },
  hairyandraw: { cms_area_id: "34e58e83-da78-43d7-9606-7fbf34ad08fa", studio_name: "Hairy and Raw" },
  hardbritlads: { cms_area_id: "9baa305b-f3f6-4854-b7e6-b9e0cbabaaad", studio_name: "Hard Brit Lads" },
  southernstrokes: { cms_area_id: "c78e6e09-7276-4c13-9c2e-8f5cf51e8bed", studio_name: "Southern Strokes" },
  touchthatboy: { cms_area_id: "e6132199-686e-44b0-a624-a6724c817a35", studio_name: "Touch That Boy" },
  twinksinshorts: { cms_area_id: "e78aca5e-111c-44d8-aba5-64994846f223", studio_name: "Twinks in Shorts" },
};

const ALL_DOMAINS = Object.keys(CONFIG);
const DOMAINS = Array.from(
  new Set(["nats.mygaycash.com", ...ALL_DOMAINS.flatMap(key => [`${key}.com`, `www.${key}.com`, `tour.${key}.com`])]),
);

export const manifest = {
  id: "stash_marsmedia", name: "Mars Media", version: "1.0.0",
  category: "adult", default_enabled: false,
  domains: DOMAINS,
  capabilities: { media: ["search", "url", "fragment"], gallery: ["url"], performer: ["search", "url"] },
};

function domain_from_url(url) {
  const lower = String(url ?? "").toLowerCase();
  return ALL_DOMAINS.find(key => lower.includes(`${key}.com`)) || null;
}

function headers_for_domain(domain) {
  return {
    "x-nats-cms-area-id": CONFIG[domain].cms_area_id,
    "x-nats-entity-decode": "1",
    "x-nats-natscode": "MC4wLjAuMC4wLjAuMC4wLjA",
  };
}

function qs(params) {
  const parts = [];
  for (const key of Object.keys(params)) {
    const value = params[key];
    if (value === undefined || value === null) continue;
    parts.push(encodeURIComponent(key) + "=" + encodeURIComponent(String(value)));
  }
  return parts.join("&");
}

function safe_date(value) {
  if (value == null) return null;
  const match = /^(\d{4}-\d{2}-\d{2})/.exec(String(value));
  return match ? match[1] : null;
}

function image_url(cdn_servers, renditions) {
  if (!renditions || typeof renditions !== "object" || !Object.keys(renditions).length) return null;
  let widest = null;
  let width = -1;
  for (const size of Object.keys(renditions)) {
    const head = size.split("-")[0];
    const candidate = /^\d+$/.test(head) ? parseInt(head, 10) : 0;
    if (candidate > width) { width = candidate; widest = size; }
  }
  if (widest == null) return null;
  const list = renditions[widest];
  const image = Array.isArray(list) ? list[0] : null;
  if (!image) return null;
  const cdn = dig(cdn_servers, image.cms_content_server_id, "settings", "url");
  if (!cdn) return null;
  return String(cdn).replace(/\/+$/, "") + String(image.fileuri) + "?" + String(image.signature);
}

function extract_names(cms_set, data_type_name) {
  const out = [];
  const types = Array.isArray(cms_set.data_types) ? cms_set.data_types : [];
  for (const type of types) {
    if (!type || type.data_type !== data_type_name) continue;
    const values = Array.isArray(type.data_values) ? type.data_values : [];
    for (const value of values) if (value && value.name != null) out.push(String(value.name));
  }
  return out;
}

function resolve_studio(domain, cms_set) {
  const names = extract_names(cms_set, "Studio");
  const name = names.length ? clean(names[0]) : CONFIG[domain].studio_name;
  const studio = { name };
  if (NETWORK_STUDIOS.has(name)) studio.parent = { name: NETWORK };
  return studio;
}

function make_api(ctx) {
  const memo = new Map();

  async function get_page(domain, page_slug) {
    const key = `page:${domain}:${page_slug}`;
    if (memo.has(key)) return memo.get(key);
    const params = qs({ cms_area_id: CONFIG[domain].cms_area_id, slug: page_slug });
    const url = `${NATS_URL}/tour_api.php/content/page?${params}`;
    const result = await json(ctx, url, { headers: headers_for_domain(domain) }).catch(() => null);
    const value = result && result.cms_page_id ? result : null;
    memo.set(key, value);
    return value;
  }

  async function get_block_id(domain, page_slug) {
    const key = `block:${domain}:${page_slug}`;
    if (memo.has(key)) return memo.get(key);
    const page = await get_page(domain, page_slug);
    const blocks = page && page.blocks;
    const value = blocks && blocks.length ? blocks[0].cms_block_id : null;
    memo.set(key, value);
    return value;
  }

  async function scene_path(domain) {
    const key = `path:${domain}`;
    if (memo.has(key)) return memo.get(key);
    const page = await get_page(domain, "/scene/:slug");
    const value = page ? "scene" : "video";
    memo.set(key, value);
    return value;
  }

  async function get_cdn_servers(domain) {
    const key = `cdn:${domain}`;
    if (memo.has(key)) return memo.get(key);
    const params = qs({ cms_area_id: CONFIG[domain].cms_area_id });
    const url = `${NATS_URL}/tour_api.php/content/config?${params}`;
    const data = await json(ctx, url, { headers: headers_for_domain(domain) });
    const value = data ? data.servers : null;
    memo.set(key, value);
    return value;
  }

  async function get_sets(domain, options = {}) {
    const { content_type, cms_set_id, slug, text_search, start = 0 } = options;
    const key = JSON.stringify(["sets", domain, content_type, cms_set_id, slug, text_search, start]);
    if (memo.has(key)) return memo.get(key);
    const block = await get_block_id(domain, "/videos");
    if (!block) { memo.set(key, []); return []; }
    const params = {
      data_types: "1", content_count: "1", count: "5", start: String(start),
      cms_block_id: block, orderby: "published_desc", status: "enabled",
      cms_area_id: CONFIG[domain].cms_area_id,
    };
    if (cms_set_id !== undefined && cms_set_id !== null) params.cms_set_ids = `[${cms_set_id}]`;
    if (content_type !== undefined && content_type !== null) params.content_type = content_type;
    if (slug !== undefined && slug !== null) params.slug = slug;
    if (text_search !== undefined && text_search !== null) params.text_search = text_search;
    const url = `${NATS_URL}/tour_api.php/content/sets?${qs(params)}`;
    const result = await json(ctx, url, { headers: headers_for_domain(domain) }).catch(() => null);
    const value = result && Object.prototype.hasOwnProperty.call(result, "total_count") ? (result.sets || []) : [];
    memo.set(key, value);
    return value;
  }

  async function get_models(domain, options = {}) {
    const { start = 0, name, slug } = options;
    const key = JSON.stringify(["models", domain, start, name, slug]);
    if (memo.has(key)) return memo.get(key);
    const block = await get_block_id(domain, "/models");
    if (!block) { memo.set(key, []); return []; }
    const params = {
      cms_data_type_id: "4", start: String(start), count: "10", orderby: "published_desc",
      cms_block_id: block, cms_area_id: CONFIG[domain].cms_area_id,
    };
    if (name !== undefined && name !== null) params.name = name;
    if (slug !== undefined && slug !== null) params.slug = slug;
    const url = `${NATS_URL}/tour_api.php/content/data-values?${qs(params)}`;
    const result = await json(ctx, url, { headers: headers_for_domain(domain) }).catch(() => null);
    const value = result && Object.hasOwn(result, "total_count") ? (result.data_values || []) : [];
    memo.set(key, value);
    return value;
  }

  return { get_page, get_block_id, scene_path, get_cdn_servers, get_sets, get_models };
}

function candidate_urls(candidate) {
  if (Array.isArray(candidate.urls) && candidate.urls.length) return candidate.urls;
  if (candidate.homepage) return [candidate.homepage];
  return [];
}

function best_match(candidates, url) {
  if (!candidates.length) return null;
  const url_domain = domain_from_url(url);
  if (url_domain) {
    for (const candidate of candidates) {
      if (candidate_urls(candidate).some(value => domain_from_url(value) === url_domain)) return candidate;
    }
  }
  return candidates[0];
}

function strip_studio_prefix(domain, title) {
  const prefix = domain.replace(/-/g, " ");
  if (title.toLowerCase().startsWith(prefix.toLowerCase())) {
    return title.slice(prefix.length).replace(/^[ -]+|[ -]+$/g, "");
  }
  return title;
}

function video_identifier_from_url(url, domain) {
  let match = /[?&]VidID=(\d+)/.exec(url);
  if (match) return ["id", match[1]];
  match = /\/(?:video|scene)\/([^/?]+)/.exec(url);
  if (match) {
    const value = match[1];
    return /^\d+$/.test(value) ? ["id", value] : ["slug", value];
  }
  match = /\/(?:tour\/)?(?:updates|trailers)\/([^/?]+)\.html/.exec(url);
  if (match) {
    let title;
    try { title = decodeURIComponent(match[1]); } catch { title = match[1]; }
    title = title.replace(/-/g, " ").replace(/_/g, " ");
    return ["search", strip_studio_prefix(domain, title)];
  }
  return null;
}

function gallery_identifier_from_url(url) {
  const match = /\/photo\/([^/?]+)/.exec(url);
  if (!match) return null;
  return /^\d+$/.test(match[1]) ? ["id", match[1]] : ["slug", match[1]];
}

async function to_media(domain, cms_set, cdn_servers, api) {
  if (!cms_set || typeof cms_set !== "object") return null;
  const title = clean(cms_set.name);
  const slug = cms_set.slug ? String(cms_set.slug) : "";
  const code = cms_set.cms_set_id != null ? String(cms_set.cms_set_id) : "";
  if (!title || !slug || !code) return null;
  const path = await api.scene_path(domain);
  const homepage = `https://tour.${domain}.com/${path}/${slug}`;
  const studio = resolve_studio(domain, cms_set);
  const companies = [{ id: null, name: studio.name, logo_path: null, origin_country: null }];
  if (studio.parent) companies.push({ id: null, name: studio.parent.name, logo_path: null, origin_country: null });
  const cast = extract_names(cms_set, "Models")
    .map((name, order) => ({ id: null, name: clean(name), character: null, order, profile_path: null }))
    .filter(entry => entry.name);
  const genres = [...extract_names(cms_set, "Category"), ...extract_names(cms_set, "Tags")]
    .map(name => ({ id: null, name: clean(name) }))
    .filter(entry => entry.name);
  return item(code, title, homepage, {
    media_type: "video",
    catalog_number: code,
    overview: String(cms_set.description || "").trim() || null,
    release_date: safe_date(cms_set.added_nice),
    poster_path: image_url(cdn_servers, dig(cms_set, "preview_formatted", "thumb") || {}),
    genres,
    production_companies: companies,
    credits: { cast, crew: [] },
  });
}

function to_gallery(domain, cms_set, cdn_servers) {
  if (!cms_set || typeof cms_set !== "object") return null;
  const title = clean(cms_set.name);
  const slug = cms_set.slug ? String(cms_set.slug) : "";
  const code = cms_set.cms_set_id != null ? String(cms_set.cms_set_id) : "";
  if (!title || !slug || !code) return null;
  const studio = resolve_studio(domain, cms_set);
  const tags = [...extract_names(cms_set, "Category"), ...extract_names(cms_set, "Tags")]
    .map(clean).filter(Boolean);
  const performers = extract_names(cms_set, "Models")
    .map(name => ({ id: null, name: clean(name), image: null }))
    .filter(entry => entry.name);
  return {
    id: code,
    title,
    homepage: `https://tour.${domain}.com/photo/${slug}`,
    overview: String(cms_set.description || "").trim() || null,
    image: image_url(cdn_servers, dig(cms_set, "preview_formatted", "thumb") || {}),
    date: safe_date(cms_set.added_nice),
    studio: studio.name,
    tags,
    performer_ids: [],
    performers,
    warnings: [],
  };
}

function to_performer(domain, cms_data, cdn_servers) {
  const name = clean(cms_data.name);
  const slug = cms_data.slug ? String(cms_data.slug) : "";
  if (!name || !slug) return null;
  const homepage = `https://tour.${domain}.com/model/${slug}`;
  const portrait = dig(cms_data, "data_detail_values", "preview", "11") || {};
  return {
    id: homepage,
    name,
    aliases: [],
    urls: [homepage],
    image: image_url(cdn_servers, portrait),
    gender: null,
  };
}

async function gather_by_domain(domains, fetch) {
  const gathered = [];
  for (const domain of domains) {
    try {
      gathered.push(...await fetch(domain));
    } catch {
      // One domain being down or changing shape must not sink the rest.
    }
  }
  return gathered;
}

async function scene_search(ctx, api, domains, options = {}) {
  const fetch_domain = async domain => {
    const cdn = await api.get_cdn_servers(domain);
    const sets = await api.get_sets(domain, {
      content_type: "video", text_search: options.query, slug: options.slug,
      cms_set_id: options.cms_set_id,
    });
    const out = [];
    for (const cms_set of sets) {
      const scene = await to_media(domain, cms_set, cdn, api);
      if (scene) out.push(scene);
    }
    return out;
  };
  return gather_by_domain(domains, fetch_domain);
}

async function gallery_search(ctx, api, domains, options = {}) {
  const fetch_domain = async domain => {
    const cdn = await api.get_cdn_servers(domain);
    const sets = await api.get_sets(domain, {
      content_type: "image", text_search: options.query, slug: options.slug,
      cms_set_id: options.cms_set_id,
    });
    const out = [];
    for (const cms_set of sets) {
      const gallery = to_gallery(domain, cms_set, cdn);
      if (gallery) out.push(gallery);
    }
    return out;
  };
  return gather_by_domain(domains, fetch_domain);
}

async function run_performer_search(ctx, api, domains, options = {}) {
  const fetch_domain = async domain => {
    const cdn = await api.get_cdn_servers(domain);
    const models = await api.get_models(domain, { name: options.name, slug: options.slug });
    const out = [];
    for (const model of models) {
      const performer = to_performer(domain, model, cdn);
      if (performer) out.push(performer);
    }
    return out;
  };
  return gather_by_domain(domains, fetch_domain);
}

async function scene_by_url(ctx, api, url) {
  const domain = domain_from_url(url);
  if (!domain) return null;
  const identifier = video_identifier_from_url(url, domain);
  if (!identifier) return null;
  const [kind, value] = identifier;
  let results;
  if (kind === "id") {
    results = await scene_search(ctx, api, [domain], { cms_set_id: value });
  } else if (kind === "slug") {
    results = await scene_search(ctx, api, [domain], { slug: value });
  } else {
    results = await scene_search(ctx, api, [domain], { query: value });
    if (!results.length) results = await scene_search(ctx, api, ALL_DOMAINS, { query: value });
    if (results.length > 1) return null;
  }
  return best_match(results, url);
}

async function gallery_by_url(ctx, api, url) {
  const domain = domain_from_url(url);
  if (!domain) return null;
  const identifier = gallery_identifier_from_url(url);
  if (!identifier) return null;
  const [kind, value] = identifier;
  const options = kind === "id" ? { cms_set_id: value } : { slug: value };
  let results = await gallery_search(ctx, api, [domain], options);
  if (!results.length) results = await gallery_search(ctx, api, ALL_DOMAINS, options);
  return best_match(results, url);
}

async function performer_by_url(ctx, api, url) {
  const domain = domain_from_url(url);
  if (!domain) return null;
  const match = /\/(?:model)\/([^/?]+)$/.exec(url);
  if (!match) return null;
  const slug = match[1];
  let results = await run_performer_search(ctx, api, [domain], { slug });
  if (!results.length) results = await run_performer_search(ctx, api, ALL_DOMAINS, { slug });
  return best_match(results, url);
}

export async function search(ctx) {
  const keyword = String(ctx.keyword || "").trim();
  if (!keyword) return [];
  const api = make_api(ctx);
  return scene_search(ctx, api, ALL_DOMAINS, { query: keyword });
}

export async function url(ctx) {
  const source = String(ctx.url || "");
  if (!domain_from_url(source)) throw new Error("不是受支持的站点");
  const api = make_api(ctx);
  const scene = await scene_by_url(ctx, api, source);
  if (!scene) throw new Error("未找到场景");
  return scene;
}

export async function fragment(ctx) {
  const title = clean(String(ctx.title || ctx.filename || ""));
  if (!title) throw new Error("片段缺少标题");
  const api = make_api(ctx);
  const results = await scene_search(ctx, api, ALL_DOMAINS, { query: title });
  const match = results.find(scene => scene.title === title);
  if (!match) throw new Error("未找到匹配的场景");
  return match;
}

export async function gallery_url(ctx) {
  const source = String(ctx.url || "");
  if (!domain_from_url(source)) throw new Error("不是受支持的站点");
  const api = make_api(ctx);
  const gallery = await gallery_by_url(ctx, api, source);
  if (!gallery) throw new Error("未找到图库");
  return gallery;
}

export async function performer_search(ctx) {
  const keyword = String(ctx.keyword || "").trim();
  if (!keyword) throw new Error("搜索关键词不能为空");
  const api = make_api(ctx);
  return run_performer_search(ctx, api, ALL_DOMAINS, { name: keyword });
}

export async function performer_url(ctx) {
  const source = String(ctx.url || "");
  if (!domain_from_url(source)) throw new Error("不是受支持的站点");
  const api = make_api(ctx);
  const performer = await performer_by_url(ctx, api, source);
  if (!performer) throw new Error("未找到演员");
  return performer;
}
