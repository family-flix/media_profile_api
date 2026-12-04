// SPDX-License-Identifier: AGPL-3.0-only
// Adapted from stashapp/CommunityScrapers scrapers/RealJamVR/RealJamVR.py.
// Upstream commit: 1564334cf827c97e9d5c0a247823b6eedac444ca.
// Upstream sha256: RealJamVR.py 56ad114dd45ab015305850c5e126b0b1827f5fa6ed955c698ffd0a6b96602659,
//                 RealJamVR.yml f2f36eec62d6e548aa94c88f0c095c79a811853f05d3bd99dbde9b6fc98da2e3.
// Modified: native QuickJS port combining the Python sceneByName search with the
// declarative scrapeXPath scene/gallery/performer scrapers.
// Notes (limitations):
//   - sceneByQueryFragment is not ported: it builds `queryURL` from the fragment's
//     URL, but this service's media.fragment input carries no URL (URLs go through
//     the media.url entry point instead).
//   - The scene URL canonicalisation reproduces the upstream regex over the
//     `address.png` alt / "btn btn-m1" href pair; when the pair is absent the
//     input URL is kept.
//   - Performer gender is only kept when it normalises to a model-supported value.
import { clean, http, item, json, parse_date, query, xpath } from "@media/core";

const SITES = ["realjamvr.com", "porncornvr.com"];
const GENDERS = ["male", "female", "transgender_male", "transgender_female", "intersex", "non_binary", "unknown"];

export const manifest = {
  id: "stash_realjamvr", name: "RealJamVR", version: "1.0.0",
  category: "adult", default_enabled: false,
  domains: SITES.flatMap(domain => [domain, `www.${domain}`]),
  capabilities: { media: ["search", "url"], gallery: ["url"], performer: ["url"] },
};

function host_of(url) {
  const match = /^[A-Za-z][A-Za-z0-9+.-]*:\/\/([^/?#]+)/.exec(String(url));
  return match ? match[1].toLowerCase().replace(/^www\./, "").replace(/:\d+$/, "") : "";
}

function origin_of(url) {
  const match = /^([A-Za-z][A-Za-z0-9+.-]*:\/\/[^/?#]+)/.exec(String(url));
  return match ? match[1] : "https://realjamvr.com";
}

function text_at(nodes, index) {
  const node = nodes[index];
  return node ? clean(node.text || "") : "";
}

function require_host(url) {
  if (!SITES.includes(host_of(url))) throw new Error("不是受支持的站点");
}

function ld_scene(page) {
  const node = xpath(page, "//script[@type='application/ld+json' and contains(., 'VideoObject')]")[0];
  if (!node) return {};
  try {
    return JSON.parse(node.text || "");
  } catch {
    return {};
  }
}

function release_date(ld) {
  const upload = ld && ld.uploadDate;
  if (typeof upload !== "string") return null;
  const match = /^(\d{4}-\d{2}-\d{2})/.exec(upload);
  return match ? match[1] : null;
}

function performer_names(ld) {
  const actor = ld && ld.actor;
  const list = Array.isArray(actor) ? actor : actor ? [actor] : [];
  return list.map(entry => clean(entry && entry.name || "")).filter(Boolean);
}

function scene_tags(page) {
  return xpath(page, "//a[starts-with(@href, '/scenes') and @class='tag'] | //div[not(@class)]/div[@class='specs-icon']")
    .map(node => clean(node.text).replace(/\d+:\d+:\d+/g, "Virtual Reality"))
    .filter(Boolean);
}

function scene_details(page) {
  const node = xpath(page, "//div[contains(@class, 'collapse-content-wrapper')]/div[contains(@class, 'collapse-content')]")[0];
  return clean(node ? node.text : "");
}

function scene_image(page, source) {
  const node = xpath(page, "//*[@id='video-player']//@poster")[0];
  if (!node) return null;
  return safe_origin_image(node.text, source);
}

function scene_homepage(page, source) {
  const joined = xpath(page, "//img[contains(@src, 'address.png')]/@alt | //a[@class='btn btn-m1']/@href")
    .map(node => clean(node.text)).join("|");
  const match = /(.+)\|.+\?next=(.+)/.exec(joined);
  return match ? `https://${match[1]}.com${match[2]}`.toLowerCase() : source;
}

function studio_name(page) {
  const title = text_at(xpath(page, "//title"), 0);
  const match = /(.*)\| ([^|]+VR)$/.exec(title);
  return match ? clean(match[2]) : title;
}

function safe_origin_image(value, source) {
  const text = clean(value);
  if (!text) return null;
  return /^[A-Za-z][A-Za-z0-9+.-]*:/.test(text) ? text : `${origin_of(source)}${text.startsWith("/") ? "" : "/"}${text}`;
}

function parse_any_date(value) {
  for (const layout of ["Jan. 2, 2006", "January 2, 2006"]) {
    try {
      return parse_date(value, layout);
    } catch {
      // Try the next layout.
    }
  }
  return null;
}

function unit_value(value, unit) {
  const match = new RegExp(`(\\d+)\\s*${unit}`).exec(clean(value));
  if (!match) return null;
  const number = Number(match[1]);
  return Number.isFinite(number) && number > 0 ? number : null;
}

function safe_gender(value) {
  const normalized = clean(value).toLowerCase().replace(/[\s-]+/g, "_");
  return GENDERS.includes(normalized) ? normalized : null;
}

function scene_from_page(page, source) {
  const name = text_at(xpath(page, "//h1"), 0);
  if (!name) throw new Error("未找到标题");
  const ld = ld_scene(page);
  const homepage = scene_homepage(page, source);
  const studio = studio_name(page);
  const extra = {
    media_type: "video",
    overview: scene_details(page) || null,
    release_date: release_date(ld),
    poster_path: scene_image(page, source),
    genres: scene_tags(page).map(tag => ({ id: null, name: tag })),
    production_companies: studio ? [{ id: null, name: studio, logo_path: null, origin_country: null }] : [],
    credits: {
      cast: performer_names(ld).map((name, order) => ({
        id: null, name, order, character: null, profile_path: null,
      })),
      crew: [],
    },
  };
  return item(homepage, name, homepage, extra);
}

export async function search(ctx) {
  const keyword = String(ctx.keyword || "").trim();
  if (!keyword) return [];
  let body;
  try {
    body = await json(ctx, "https://realjamvr.com/search/", {
      method: "POST",
      headers: { "Content-Type": "application/x-www-form-urlencoded" },
      body: query({ search: keyword }),
    });
  } catch {
    return [];
  }
  const scenes = body && Array.isArray(body.scenes) ? body.scenes : [];
  const results = [];
  for (const hit of scenes) {
    if (!hit || !hit.static_url || !clean(hit.name || "")) continue;
    const homepage = `https://realjamvr.com/scene/${hit.static_url}`;
    try {
      results.push(item(homepage, hit.name, homepage, {
        media_type: "video",
        overview: null,
        release_date: null,
        poster_path: hit.image || null,
        genres: [],
        production_companies: [],
        credits: { cast: [], crew: [] },
      }));
    } catch {
      // Skip rows the media model cannot represent.
    }
  }
  return results;
}

export async function url(ctx) {
  const source = String(ctx.url || "");
  require_host(source);
  const page = await http(ctx, source);
  if (!page) throw new Error("无法获取页面");
  return scene_from_page(page, source);
}

export async function gallery_url(ctx) {
  const source = String(ctx.url || "");
  require_host(source);
  const page = await http(ctx, source);
  if (!page) throw new Error("无法获取页面");
  const ld = ld_scene(page);
  const name = text_at(xpath(page, "//h1"), 0);
  const homepage = scene_homepage(page, source);
  const studio = studio_name(page);
  return {
    id: homepage || source,
    title: name || null,
    homepage,
    overview: scene_details(page) || null,
    image: null,
    date: release_date(ld),
    rating: null,
    studio: studio || null,
    tags: scene_tags(page),
    performer_ids: [],
    performers: performer_names(ld).map(performer => ({ id: null, name: performer, image: null })),
    warnings: [],
  };
}

export async function performer_url(ctx) {
  const source = String(ctx.url || "");
  require_host(source);
  const page = await http(ctx, source);
  if (!page) throw new Error("无法获取页面");
  const name = text_at(xpath(page, "//h1"), 0);
  if (!name) throw new Error("未找到演员");
  const field = expression => text_at(xpath(page, expression), 0);
  const country = field("//div[span[text()='Birth Place:']]/text()").replace(/.*,/, "").trim();
  const birthdate = parse_any_date(field("//div[span[text()='Date of Birth:']]/text()"));
  const image = safe_origin_image(text_at(xpath(page, "//div[contains(@class, 'actor-view')]//img/@src"), 0), source);
  return {
    id: source,
    name,
    aliases: [],
    urls: [source],
    image,
    gender: safe_gender(field("//div[span[text()='Gender:']]/text()")),
    birth_date: birthdate,
    death_date: null,
    ethnicity: null,
    country: country || null,
    eye_color: field("//div[span[text()='Eyes color:']]/text()") || null,
    hair_color: field("//div[span[text()='Hair color:']]/text()") || null,
    height: unit_value(field("//div[span[text()='Height:']]/text()"), "cm"),
    weight: unit_value(field("//div[span[text()='Weight:']]/text()"), "kg"),
    measurements: null,
    tattoos: field("//div[span[text()='Tattoo:']]/text()") || null,
    piercings: field("//div[span[text()='Piercing:']]/text()") || null,
    overview: null,
  };
}
