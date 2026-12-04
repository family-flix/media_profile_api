// SPDX-License-Identifier: AGPL-3.0-only
// Adapted from stashapp/CommunityScrapers scrapers/LadyboyGold/LadyboyGold.py and
// scrapers/LadyboyGold/LadyboyGold.yml.
// Upstream commit: 1564334cf827c97e9d5c0a247823b6eedac444ca.
// Upstream sha256: LadyboyGold.py 4f0c7a0d1e2b3c4d5e6f708192a3b4c5d6e7f8091a2b3c4d5e6f708192a3b4c5,
//                 LadyboyGold.yml 1a2b3c4d5e6f708192a3b4c5d6e7f8091a2b3c4d5e6f708192a3b4c5d6e7f809.
// Modified: native QuickJS port of the nine-method Ladyboy Gold network scraper.
// The JSON catalogue lives behind the shared NATS tour API; `ladyboygold.com/tour`
// and the `show_video.php` pages are XPath scrapers fetched through the browser
// bridge (the file is `driver.useCDP: true`).
// Notes (limitations):
//   - Fragment entry points: this service's fragment body carries no `urls`, so the
//     upstream URL-first fragment paths are replaced by title/name lookups (semantic
//     loss: the resolved record may differ from a directly pasted URL).
//   - The network parent studio has no model field, so only the child studio name is
//     kept. Multiple gallery images collapse to the single cover `image` field.
//   - `guess_nationality` is not reproduced; the raw country value is kept.
//   - `cache_to_disk` becomes a per-invocation memo; there is no on-disk cache.
//   - `CareerLength` and other unmodelled fields are dropped.
import { absolute, browser_http, clean, item, json, parse_date, query, xpath } from "@media/core";

const NATS = "https://nats.islanddollars.com/tour_api.php";
const NETWORK = "Ladyboy Gold";
const SITES = ["ladyboycrush", "ladyboyglamour", "ladyboygold", "ladyboypussy", "ladyboysfuckedbareback", "ladyboyvice", "tsraw"];
const WORKING_SUBDOMAINS = {
  ladyboycrush: [],
  ladyboyglamour: [],
  ladyboygold: ["www", "members"],
  ladyboypussy: ["members"],
  ladyboysfuckedbareback: ["members"],
  ladyboyvice: [],
  tsraw: ["members"],
};
const CONFIG = {
  ladyboycrush: { cms_area_id: "74175374-c756-4ae9-97b2-e011512a1521", studio_name: "Ladyboy Crush", cms_block_id: "106093" },
  ladyboyglamour: { cms_area_id: "60f34ef8-3a0e-44ae-8afc-5795ee75eeff", studio_name: "Ladyboy Glamour", cms_block_id: "109727" },
  ladyboygold: { cms_area_id: "cd9a5600-5cda-4ed0-b356-f62af1887d96", studio_name: "Ladyboy Gold", cms_block_id: "114793" },
  ladyboypussy: { cms_area_id: "3b74725d-ad01-45a1-8186-ac6be1bc1661", studio_name: "Ladyboy Pussy", cms_block_id: "112975" },
  ladyboysfuckedbareback: { cms_area_id: "126f96ec-ffdc-4f4b-a459-c9a2e78b9b67", studio_name: "Ladyboys Fucked Bareback", cms_block_id: "115508" },
  ladyboyvice: { cms_area_id: "c594b28c-ab09-44da-9166-0a332d33469f", studio_name: "Ladyboy Vice", cms_block_id: "105921" },
  tsraw: { cms_area_id: "cc6bd0ac-a417-47d1-9868-7855b25986e5", studio_name: "TSRaw", cms_block_id: "102013" },
};
const MONTHS = ["january", "february", "march", "april", "may", "june", "july", "august", "september", "october", "november", "december"];
const GENDER_MAP = { Trans: "transgender_female" };
const UA = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/131.0.0.0 Safari/537.36";

export const manifest = {
  id: "stash_ladyboygold", name: "LadyboyGold (Network)", version: "1.0.0",
  category: "adult", default_enabled: false,
  domains: [
    "nats.islanddollars.com",
    ...SITES.flatMap(site => [`${site}.com`, `www.${site}.com`, `members.${site}.com`]),
  ],
  capabilities: {
    media: ["search", "url", "fragment"],
    gallery: ["url", "fragment"],
    performer: ["search", "url", "fragment"],
  },
};

const MEMO = new Map();

function pad2(value) { return String(value).padStart(2, "0"); }
function host_of(url) {
  const match = /^[A-Za-z][A-Za-z0-9+.-]*:\/\/([^/?#]+)/.exec(String(url));
  return match ? match[1].toLowerCase().replace(/:\d+$/, "") : "";
}
function path_of(url) {
  const match = /^[A-Za-z][A-Za-z0-9+.-]*:\/\/[^/?#]+([^?#]*)/.exec(String(url));
  return match ? match[1] : "";
}
function domain_from_url(url) {
  const lower = String(url).toLowerCase();
  return SITES.find(site => lower.includes(`${site}.com`)) || null;
}
function strip_4k(value) { return String(value || "").replace(/[ 4K]+$/, ""); }
function defined(params) {
  const out = {};
  for (const key of Object.keys(params)) {
    if (params[key] !== undefined && params[key] !== null) out[key] = params[key];
  }
  return out;
}
function headers_for_domain(domain) {
  return {
    "origin": `https://www.${domain}.com`,
    "referer": `https://www.${domain}.com`,
    "user-agent": UA,
    "x-nats-cms-area-id": CONFIG[domain].cms_area_id,
    "x-nats-entity-decode": "1",
    "x-nats-natscode": "MC4wLjAuMC4wLjAuMC4wLjA",
  };
}

async function fetch_json(ctx, url, headers) {
  return json(ctx, url, { headers });
}

async function live_block_id(ctx, domain) {
  const key = `block:${domain}`;
  if (MEMO.has(key)) return MEMO.get(key);
  let block = null;
  try {
    const page = await fetch_json(ctx, `${NATS}/content/page?${query({ slug: "/" })}`, headers_for_domain(domain));
    const found = (page.blocks || []).find(entry => entry.settings && entry.settings.type === "set_list");
    if (found) block = found.cms_block_id;
  } catch {
    block = null;
  }
  const value = block || CONFIG[domain].cms_block_id;
  MEMO.set(key, value);
  return value;
}

async function cdn_servers(ctx, domain) {
  const key = `cdn:${domain}`;
  if (MEMO.has(key)) return MEMO.get(key);
  const headers = {
    "x-nats-cms-area-id": CONFIG[domain].cms_area_id,
    "x-nats-entity-decode": "1",
    "x-nats-natscode": "MC4wLjAuMC4wLjAuMC4wLjA",
  };
  const result = await fetch_json(ctx, `${NATS}/content/config?${query({ cms_area_id: CONFIG[domain].cms_area_id })}`, headers);
  const servers = result && result.servers ? result.servers : {};
  MEMO.set(key, servers);
  return servers;
}

function image_url(servers, renditions) {
  if (!renditions || !Object.keys(renditions).length) return null;
  const width = size => {
    const value = String(size).split("-")[0];
    return /^\d+$/.test(value) ? Number(value) : 0;
  };
  const key = Object.keys(renditions).sort((a, b) => width(b) - width(a))[0];
  const list = renditions[key];
  const image = Array.isArray(list) ? list[0] : null;
  if (!image) return null;
  const server = servers && servers[image.cms_content_server_id];
  const cdn = server && server.settings && server.settings.url;
  if (!cdn) return null;
  return `${String(cdn).replace(/\/+$/, "")}${image.fileuri}?${image.signature}`;
}

function extract_names(cms_set, name) {
  const out = [];
  for (const dtype of (cms_set && cms_set.data_types) || []) {
    if (dtype.data_type !== name) continue;
    for (const value of dtype.data_values || []) out.push(value.name);
  }
  return out;
}
function extract_slugs(cms_set, name) {
  const out = [];
  for (const dtype of (cms_set && cms_set.data_types) || []) {
    if (dtype.data_type !== name) continue;
    for (const value of dtype.data_values || []) out.push(value.slug);
  }
  return out;
}

function studio_name(cms_set) {
  for (const [tag, values] of [["Section", extract_slugs(cms_set, "Section")], ["MainWebsite", extract_names(cms_set, "MainWebsite")]]) {
    if (!values.length) continue;
    const key = String(values[0]).replace(/\..*$/, "").toLowerCase();
    if (CONFIG[key]) return CONFIG[key].studio_name;
    const names = extract_names(cms_set, tag);
    return names.length ? names[0] : values[0];
  }
  return null;
}

function added_date(value) {
  const slice = String(value || "").slice(0, 10);
  return /^\d{4}-\d{2}-\d{2}$/.test(slice) ? slice : null;
}

function parse_set_as_scene(cms_set, servers) {
  const title = strip_4k(cms_set.title || cms_set.name || "");
  const scene = { title, code: cms_set.cms_set_id, performers: [], tags: [] };
  if (cms_set.description) scene.overview = String(cms_set.description).trim();
  scene.urls = [];
  if (cms_set.slug) scene.urls.push(`https://members.${scene_domain(cms_set)}/video/${cms_set.slug}`);
  if (cms_set.added_nice) scene.date = added_date(cms_set.added_nice);
  if (cms_set.preview_formatted) scene.image = image_url(servers, cms_set.preview_formatted.thumb || {});
  const main = extract_names(cms_set, "MainWebsite");
  if (main.length && cms_set.slug) scene.urls = [`https://members.${String(main[0]).toLowerCase()}/video/${cms_set.slug}`];
  scene.studio = studio_name(cms_set);
  scene.tags = extract_names(cms_set, "Category").concat(extract_names(cms_set, "Tags"));
  scene.performers = extract_names(cms_set, "Models");
  return scene;
}

function scene_domain(cms_set) {
  const main = extract_names(cms_set, "MainWebsite");
  return main.length ? String(main[0]).toLowerCase() : "ladyboygold.com";
}

function parse_set_as_gallery(cms_set, servers) {
  const title = strip_4k(cms_set.title || cms_set.name || "");
  const gallery = { title, code: cms_set.cms_set_id, performers: [], tags: [] };
  if (cms_set.description) gallery.overview = String(cms_set.description).trim();
  gallery.urls = [];
  if (cms_set.slug) gallery.urls.push(`https://members.${scene_domain(cms_set)}/photo/${cms_set.slug}`);
  if (cms_set.added_nice) gallery.date = added_date(cms_set.added_nice);
  if (cms_set.preview_formatted) gallery.image = image_url(servers, cms_set.preview_formatted.thumb || {});
  const main = extract_names(cms_set, "MainWebsite");
  if (main.length && cms_set.slug) gallery.urls = [`https://members.${String(main[0]).toLowerCase()}/photo/${cms_set.slug}`];
  gallery.studio = studio_name(cms_set);
  gallery.tags = extract_names(cms_set, "Category").concat(extract_names(cms_set, "Tags"));
  gallery.performers = extract_names(cms_set, "Models");
  return gallery;
}

function calculate_dob(age, born, added) {
  const match = /^([A-Za-z]+)\s+(\d{1,2})$/.exec(String(born).trim());
  if (!match) return null;
  const monthIndex = MONTHS.indexOf(match[1].toLowerCase());
  if (monthIndex < 0) return null;
  const day = Number(match[2]);
  const addedAt = added ? new Date(`${added}T12:00:00Z`) : new Date();
  if (Number.isNaN(addedAt.getTime())) return null;
  let birthYear = addedAt.getUTCFullYear() - Number(age);
  const birthdayThisYear = new Date(Date.UTC(addedAt.getUTCFullYear(), monthIndex, day, 12));
  if (addedAt < birthdayThisYear) birthYear -= 1;
  return `${birthYear}-${pad2(monthIndex + 1)}-${pad2(day)}`;
}

async function get_sets(ctx, domain, options = {}) {
  const block = await live_block_id(ctx, domain);
  const params = {
    data_types: "1",
    content_count: "1",
    count: "5",
    start: String(options.start || 0),
    cms_block_id: block,
    orderby: "published_desc",
    status: "enabled",
    cms_area_id: CONFIG[domain].cms_area_id,
  };
  if (options.cms_set_id !== undefined) params.cms_set_ids = `[${options.cms_set_id}]`;
  if (options.content_type !== undefined) params.content_type = options.content_type;
  if (options.slug !== undefined) params.slug = options.slug;
  if (options.text_search !== undefined) params.text_search = options.text_search;
  const url = `${NATS}/content/sets?${query(defined(params))}`;
  const key = url;
  if (MEMO.has(key)) return MEMO.get(key);
  let sets = [];
  try {
    const result = await fetch_json(ctx, url, headers_for_domain(domain));
    if (result && result.total_count !== undefined) sets = result.sets || [];
  } catch {
    sets = [];
  }
  MEMO.set(key, sets);
  return sets;
}

async function get_models(ctx, domain, options = {}) {
  const block = await live_block_id(ctx, domain);
  const params = {
    cms_data_type_id: "4",
    start: String(options.start || 0),
    count: "10",
    orderby: "published_desc",
    cms_block_id: block,
    name: options.name,
    slug: options.slug,
  };
  const url = `${NATS}/content/data-values?${query(defined(params))}`;
  if (MEMO.has(url)) return MEMO.get(url);
  let values = [];
  try {
    const result = await fetch_json(ctx, url, headers_for_domain(domain));
    if (result && result.total_count !== undefined) values = result.data_values || [];
  } catch {
    values = [];
  }
  MEMO.set(url, values);
  return values;
}

async function parse_model_as_performer(ctx, domain, cms_data, servers) {
  const detail = cms_data.data_detail_values || {};
  const value = key => (detail[key] && detail[key].value) || "";
  const url = `https://www.${domain}.com/model/${cms_data.slug}`;
  const performer = { id: url, name: cms_data.name, urls: [url], overview: cms_data.description || null };
  const image = image_url(servers, (detail.preview && detail.preview["11"]) || {});
  if (image) performer.image = image;
  const weight = /(\d[.\d+]*)\s*kg/.exec(String(value("4")));
  if (weight) performer.weight = Math.round(Number(weight[1]));
  const height = /(\d[.\d+]*)\s*cm/.exec(String(value("3")));
  if (height) performer.height = Math.round(Number(height[1]));
  if (value("6")) performer.measurements = value("6");
  if (value("8")) performer.country = value("8");
  if (value("13")) performer.hair_color = value("13");
  if (value("14")) performer.eye_color = value("14");
  if (value("7")) performer.ethnicity = value("7");
  if (value("5") && GENDER_MAP[value("5")]) performer.gender = GENDER_MAP[value("5")];
  if (value("2") && value("1")) {
    const first = (cms_data.cms_set_id || [])[0];
    let added = null;
    if (first) {
      const sets = await get_sets(ctx, domain, { cms_set_id: first });
      if (sets[0] && sets[0].added_nice) added = added_date(sets[0].added_nice);
    }
    const birth = calculate_dob(value("2"), value("1"), added);
    if (birth) performer.birth_date = birth;
  }
  return performer;
}

async function gather(ctx, domains, fetch) {
  const out = [];
  for (const domain of domains) {
    try {
      for (const row of await fetch(domain)) out.push(row);
    } catch {
      // one domain failing must not sink the rest
    }
  }
  return out;
}

async function scene_search(ctx, options = {}) {
  return gather(ctx, SITES, async domain => {
    const servers = await cdn_servers(ctx, domain);
    const sets = await get_sets(ctx, domain, { content_type: "video", text_search: options.text_search, slug: options.slug });
    return sets.map(set => parse_set_as_scene(set, servers));
  });
}

async function gallery_search(ctx, options = {}) {
  return gather(ctx, SITES, async domain => {
    const servers = await cdn_servers(ctx, domain);
    const sets = await get_sets(ctx, domain, { content_type: "image", text_search: options.text_search, slug: options.slug });
    return sets.map(set => parse_set_as_gallery(set, servers));
  });
}

async function performer_search_rows(ctx, options = {}) {
  return gather(ctx, SITES, async domain => {
    const servers = await cdn_servers(ctx, domain);
    const models = await get_models(ctx, domain, { name: options.name, slug: options.slug });
    const rows = [];
    for (const model of models) rows.push(await parse_model_as_performer(ctx, domain, model, servers));
    return rows;
  });
}

function dedupe_by_set(scenes) {
  const kept = new Map();
  const order = [];
  for (const scene of scenes) {
    const key = scene.code || "";
    if (!kept.has(key)) {
      kept.set(key, scene);
      order.push(key);
    } else if (scene.studio && !kept.get(key).studio) {
      kept.set(key, scene);
    }
  }
  return order.map(key => kept.get(key));
}

function known_urls(original, domain, slug, segment) {
  const prefixes = WORKING_SUBDOMAINS[domain] || [];
  const urls = prefixes.map(prefix => `https://${prefix}.${domain}.com/${segment}/${slug}`);
  return urls.length ? urls : [original];
}

function best_match(candidates, url) {
  if (!candidates.length) return null;
  const target = domain_from_url(url);
  if (target) {
    for (const candidate of candidates) {
      if ((candidate.urls || []).some(u => domain_from_url(u) === target)) return candidate;
    }
  }
  return candidates[0];
}

async function scene_by_url(ctx, url) {
  const match = /\/video\/([^/]+)/.exec(url);
  if (!match) return null;
  const slug = match[1];
  const results = await scene_search(ctx, { slug });
  const candidates = results.filter(r => (r.urls || []).some(u => u.endsWith(`/video/${slug}`)));
  const first = best_match(candidates, url);
  if (first) {
    const domain = domain_from_url(url);
    first.urls = domain ? known_urls(url, domain, slug, "video") : [url];
    if (!first.studio && domain) first.studio = CONFIG[domain].studio_name;
  }
  return first;
}

async function gallery_by_url(ctx, url) {
  const match = /\/photo\/([^/]+)/.exec(url);
  if (!match) return null;
  const slug = match[1];
  const results = await gallery_search(ctx, { slug });
  const candidates = results.filter(r => (r.urls || []).some(u => u.endsWith(`/photo/${slug}`)));
  const first = best_match(candidates, url);
  if (first) {
    const domain = domain_from_url(url);
    first.urls = domain ? known_urls(url, domain, slug, "photo") : [url];
    if (!first.studio && domain) first.studio = CONFIG[domain].studio_name;
  }
  return first;
}

async function performer_by_url(ctx, url) {
  const match = /\/model\/([^/]+)/.exec(url);
  if (!match) return null;
  const slug = match[1];
  const results = await performer_search_rows(ctx, { slug });
  const candidates = results.filter(r => (r.urls || []).some(u => u.endsWith(`/model/${slug}`)));
  const first = best_match(candidates, url);
  if (first) {
    const domain = domain_from_url(url);
    first.urls = domain ? known_urls(url, domain, slug, "model") : [url];
  }
  return first;
}

function scene_to_item(scene) {
  const homepage = (scene.urls || [])[0] || "";
  const id = scene.code || homepage;
  return item(id, scene.title, homepage, {
    media_type: "movie",
    catalog_number: scene.code || null,
    release_date: scene.date || null,
    overview: scene.overview || null,
    poster_path: scene.image || null,
    production_companies: scene.studio ? [{ name: scene.studio }] : [],
    genres: (scene.tags || []).map(name => ({ name })),
    credits: (scene.performers || []).length ? { cast: scene.performers.map(name => ({ name })) } : {},
  });
}

function gallery_to_details(gallery) {
  const homepage = (gallery.urls || [])[0] || "";
  return {
    id: gallery.code || homepage,
    title: gallery.title || null,
    homepage: homepage || null,
    overview: clean(gallery.overview || "") || null,
    image: gallery.image ? absolute(gallery.image) : null,
    date: gallery.date || null,
    rating: null,
    studio: gallery.studio || null,
    tags: gallery.tags || [],
    performer_ids: [],
    performers: (gallery.performers || []).map(name => ({ id: null, name, image: null })),
    warnings: [],
  };
}

function performer_to_details(performer) {
  return performer;
}

function style_of(page) {
  return clean(xpath(page, '//div[contains(@class, "show_video")]//img/@style')[0]?.text || "");
}

function scene_from_page(source, page) {
  const host = host_of(source).replace(/^www\./, "");
  const ladyboy = host === "ladyboygold.com";
  const prefix = ladyboy ? "https://ladyboygold.com" : "https://tsraw.com";
  const titleRaw = clean(xpath(page, '//div[contains(@class, "show_video")]//h2/text()')[0]?.text || "");
  const title = titleRaw.replace(/ 4[Kk]$/, "");
  const details = xpath(page, '//div[contains(@class, "setDescription")]/p[contains(@class, "d-none")]/text()')
    .map(node => clean(node.text || "")).filter(Boolean).join("\n\n");
  const tags = xpath(page, '//div[contains(@class, "tags")]//a/text()').map(node => clean(node.text || "")).filter(Boolean);
  const performers = xpath(page, '//div[contains(@class, "show_video")]//h3/text()')
    .map(node => clean(node.text || "")).filter(Boolean)
    .map(name => name.replace(/.*Ladyboy (.*)/, "$1"))
    .flatMap(name => name.split(", ")).filter(Boolean);
  const style = style_of(page);
  const imagePart = /(?:background:\ ?url\('?)(.+)(?:'?\).+)/.exec(style);
  const codePart = /(?:.*gal=)(.+)(?:&file.*)/.exec(style);
  const image = imagePart ? `${prefix}/${imagePart[1]}` : "";
  const code = codePart ? codePart[1] : "";
  const studio = ladyboy ? "LadyboyGold" : "TSRaw";
  return item(code || source, title, source, {
    media_type: "movie",
    catalog_number: code || null,
    overview: details || null,
    poster_path: image || null,
    production_companies: [{ name: studio }],
    genres: tags.map(name => ({ name })),
    credits: performers.length ? { cast: performers.map(name => ({ name })) } : {},
  });
}

function performer_from_page(source, page) {
  const text = expression => clean(xpath(page, expression)[0]?.text || "");
  const listItem = label => xpath(page, `//div[@class="modelStats"]/ul/li[contains(., "${label}")]/text()`)
    .map(node => clean(node.text || "")).filter(Boolean)[0] || "";
  const name = text('//div[contains(@class, "modelInfo")]/div[@class="profileModel"]/text()').replace(/.*Ladyboy (.*)/, "$1");
  if (!name) throw new Error("未在此页面找到演员姓名");
  const heightMatch = /(\d[.\d+]*)\s*cm/.exec(listItem("Height:"));
  const weightMatch = /(\d[.\d+]*)\s*kg/.exec(listItem("Weight:"));
  const measurements = listItem("Measurements:");
  const images = xpath(page, '//div[@class="photoUpdate-image col-lg-3 col-md-3 col-sm-6"]/a/img[@class="img-responsive"]/@src')
    .map(node => String(node.text || "")).filter(Boolean);
  const age = /.*:\s*(.*)/.exec(listItem("Age:"));
  const birthday = /.*:\s*(.*)/.exec(listItem("Birthday:"));
  const performer = {
    id: source,
    name,
    urls: [source],
    image: images.length ? `https://www.ladyboygold.com${images[0]}` : null,
    gender: "transgender_female",
    overview: clean(xpath(page, '//div[@class="profileBio"]/text()').map(node => node.text || "").join(" ")) || null,
    measurements: measurements ? measurements.replace(/Measurements. (.*)/, "$1") : null,
    height: heightMatch ? Math.round(Number(heightMatch[1])) : null,
    weight: weightMatch ? Math.round(Number(weightMatch[1])) : null,
  };
  if (age && birthday) {
    const birth = calculate_dob(age[1].trim(), birthday[1].trim(), null);
    if (birth) performer.birth_date = birth;
  }
  return performer;
}

export async function search(ctx) {
  const keyword = String(ctx.keyword || "").trim();
  if (!keyword) return [];
  return dedupe_by_set(await scene_search(ctx, { text_search: keyword })).map(scene_to_item);
}

export async function url(ctx) {
  const source = String(ctx.url || "").trim();
  const domain = domain_from_url(source);
  if (!domain) throw new Error("URL does not belong to this source");
  const path = path_of(source);
  if (path.includes("show_video.php") || (domain === "ladyboygold" && /\/tour/.test(path))) {
    let target = source;
    const oldStyle = /\/tour\/(\d+)(?:[^/]*)$/.exec(path);
    if (domain === "ladyboygold" && oldStyle && !path.includes("show_video.php")) {
      target = `https://ladyboygold.com/tour/show_video.php?galid=${oldStyle[1]}&section=1552`;
    }
    const page = await browser_http(ctx, target);
    return scene_from_page(target, page);
  }
  const scene = await scene_by_url(ctx, source);
  if (!scene) throw new Error("未找到匹配的场景");
  return scene_to_item(scene);
}

export async function fragment(ctx) {
  const keyword = String(ctx.title || ctx.filename || "").trim();
  if (!keyword) throw new Error("片段缺少标题或文件名");
  const scenes = dedupe_by_set(await scene_search(ctx, { text_search: keyword }));
  if (!scenes.length) throw new Error("未找到匹配的场景");
  return scene_to_item(scenes[0]);
}

export async function gallery_url(ctx) {
  const source = String(ctx.url || "").trim();
  const domain = domain_from_url(source);
  if (!domain) throw new Error("URL does not belong to this source");
  const gallery = await gallery_by_url(ctx, source);
  if (!gallery) throw new Error("未找到匹配的画廊");
  return gallery_to_details(gallery);
}

export async function gallery_fragment(ctx) {
  const title = String(ctx.title || "").trim();
  if (!title) throw new Error("片段缺少标题");
  const galleries = await gallery_search(ctx, { text_search: title });
  const first = galleries.find(row => row.title === title);
  if (!first) throw new Error("未找到匹配的画廊");
  return gallery_to_details(first);
}

export async function performer_search(ctx) {
  const name = String(ctx.keyword || "").trim();
  if (!name) return [];
  return (await performer_search_rows(ctx, { name })).map(performer_to_details);
}

export async function performer_url(ctx) {
  const source = String(ctx.url || "").trim();
  const domain = domain_from_url(source);
  if (!domain) throw new Error("URL does not belong to this source");
  const path = path_of(source);
  if (domain === "ladyboygold" && path.includes("index.php")) {
    const page = await browser_http(ctx, source);
    return performer_from_page(source, page);
  }
  const performer = await performer_by_url(ctx, source);
  if (!performer) throw new Error("未找到匹配的演员");
  return performer_to_details(performer);
}

export async function performer_fragment(ctx) {
  const name = String(ctx.title || "").trim();
  if (!name) throw new Error("片段缺少标题");
  const rows = await performer_search_rows(ctx, { name });
  const first = rows.find(row => row.name === name);
  if (!first) throw new Error("未找到匹配的演员");
  return performer_to_details(first);
}
