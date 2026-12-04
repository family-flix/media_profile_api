// SPDX-License-Identifier: AGPL-3.0-only
// Adapted from stashapp/CommunityScrapers scrapers/RealityLovers/RealityLovers.py and RealityLovers.yml.
// Upstream commit: 1564334cf827c97e9d5c0a247823b6eedac444ca.
// Upstream sha256: RealityLovers.py e9185e8b284dda142b1899515b163e2eb14e9160f5f941c97254ffaec9c1a0b5,
//                 RealityLovers.yml d39115ad85a44d37636aca26e707751294212bc649187485ba948cae8883786c.
// Modified: native QuickJS port of the JSON engine API for scene (url/search/fragment)
// and performer (url). The static `agreedToDisclaimer` cookie is sent as a header
// because the sandbox has no cookie jar.
// Notes (limitations):
//   - Upstream probes image candidates with `is_valid_url` (HEAD). CDN hosts are
//     outside `manifest.domains`, so the probe is not ported: the first filename
//     transform is used for scene posters, and the widest srcset URL for performer
//     images.
//   - `sceneByFragment` upstream walks `fragment.urls` first; this service's
//     fragment input has no URL, so only the title path is ported.
//   - Performer tags have no model field and are dropped.
import { clean, item, json, parse_date, query } from "@media/core";

const STUDIOS = {
  "playgirlstories.com": "Play Girl Stories",
  "realitylovers.com": "Reality Lovers",
  "tsvirtuallovers.com": "TS Virtual Lovers",
  "wearecrazy.com": "We Are Crazy",
};
const UA = "Mozilla/5.0 (Windows NT 10.0; Win64; x64; rv:79.0) Gecko/20100101 Firefox/79.0";
const DISCLAIMER_COOKIE = "agreedToDisclaimer=true";

export const manifest = {
  id: "stash_realitylovers", name: "RealityLovers", version: "1.0.0",
  category: "adult", default_enabled: false,
  domains: Object.keys(STUDIOS).flatMap(domain => [domain, `www.${domain}`, `engine.${domain}`]),
  capabilities: { media: ["search", "url", "fragment"], performer: ["url"] },
};

function host_of(url) {
  const match = /^[A-Za-z][A-Za-z0-9+.-]*:\/\/([^/?#]+)/.exec(String(url));
  return match ? match[1].toLowerCase().replace(/^www\./, "").replace(/:\d+$/, "") : "";
}

function with_host(url, host) {
  return String(url).replace(/^([A-Za-z][A-Za-z0-9+.-]*:\/\/)[^/?#]+/, "$1" + host);
}

function split_url(url) {
  const host = host_of(url);
  if (!Object.prototype.hasOwnProperty.call(STUDIOS, host)) return null;
  const match = /\/(\d+)(?:\/|$)/.exec(String(url));
  return match ? [host, match[1]] : null;
}

function safe_date(value) {
  if (value == null) return null;
  const match = /^(\d{4}-\d{2}-\d{2})/.exec(String(value));
  return match ? match[1] : null;
}

function parse_released(value) {
  const plain = clean(value).replace(/(\d+)(?:st|nd|rd|th)/, "$1");
  try {
    return parse_date(plain, "Jan 2 2006");
  } catch {
    return null;
  }
}

function clean_text(html) {
  return String(html ?? "")
    .split(/<\/?p>/i)
    .map(clean)
    .filter(Boolean)
    .join("\n\n");
}

function to_tags(names) {
  const seen = new Set();
  const out = [];
  for (const name of names) {
    const value = clean(name);
    if (value && !seen.has(value)) {
      seen.add(value);
      out.push({ id: null, name: value });
    }
  }
  return out;
}

function srcset_by_width(srcset) {
  return String(srcset || "")
    .split(",")
    .map(entry => entry.trim().split(/\s+/))
    .filter(parts => parts[0])
    .map(parts => ({ url: parts[0], width: parts[1] ? parseInt(parts[1], 10) || 0 : 0 }))
    .sort((a, b) => b.width - a.width)
    .map(entry => entry.url);
}

const FILENAME_TRANSFORMS = [
  source => source.replace(/[^/]+$/, "00_Main_photo_Large.jpg"),
  source => source.replace(/[^/]+$/, "00-Main-photo-Large.jpg"),
  source => source.replace(/\w+_main_/, "").replace("small.jpg", "large@2x.jpg"),
];

function scene_image(srcset) {
  const first = String(srcset || "").trim().split(/\s+/)[0];
  return first ? FILENAME_TRANSFORMS[0](first) : null;
}

function api_get(ctx, domain, endpoint, params) {
  const base = `https://engine.${domain}/content/${endpoint}`;
  const url = params ? `${base}?${query(params)}` : base;
  return json(ctx, url, {
    headers: { Referer: `https://${domain}/`, Cookie: DISCLAIMER_COOKIE, "User-Agent": UA },
  }).catch(() => null);
}

async function scene_by_url(ctx, url) {
  const parts = split_url(url);
  if (!parts) return null;
  const [domain, scene_id] = parts;
  const data = await api_get(ctx, domain, "videoDetail", { contentId: scene_id });
  if (!data || typeof data !== "object") return null;

  const title = clean(String(data.title ?? "")).replace(/\s+VR(?: Porn(?: Video)?)?$/, "");
  if (!title) return null;
  let studio = STUDIOS[domain];
  let urls = [String(url)];
  if (title.toLowerCase().includes("play girl stories")) {
    studio = "Play Girl Stories";
    urls = [with_host(url, "playgirlstories.com"), with_host(url, "realitylovers.com")];
  }

  const tag_names = (Array.isArray(data.categories) ? data.categories : []).map(c => c && c.name);
  tag_names.push("Virtual Reality");
  const images = Array.isArray(data.mainImages) ? data.mainImages : [];
  const main_image = images[0];
  if (main_image && main_image.perspective === "VOYEUR") {
    tag_names.push("Non-POV", "Voyeur");
  }

  const starring = Array.isArray(data.starring) ? data.starring : [];
  const cast = starring
    .filter(actor => actor && clean(actor.name))
    .map((actor, order) => ({
      id: null,
      name: clean(actor.name),
      character: null,
      order,
      profile_path: null,
    }));

  return item(String(data.contentId ?? scene_id), title, urls[0], {
    media_type: "video",
    catalog_number: data.contentId == null ? null : String(data.contentId),
    overview: clean_text(data.description) || null,
    release_date: safe_date(data.releaseDate),
    poster_path: main_image ? scene_image(main_image.imgSrcSet) : null,
    genres: to_tags(tag_names),
    production_companies: [{ id: null, name: studio, logo_path: null, origin_country: null }],
    credits: { cast, crew: [] },
  });
}

function search_domain(ctx, domain, keyword) {
  return api_get(ctx, domain, "search", {
    max: 100000,
    page: 0,
    pornstar: 0,
    category: 0,
    perspective: "",
    sort: "",
    s: keyword,
  }).then(results => {
    const contents = results && Array.isArray(results.contents) ? results.contents : [];
    const scenes = [];
    for (const result of contents) {
      if (!result) continue;
      const title = clean(result.title);
      const homepage = result.videoUri ? `https://${domain}/${result.videoUri}` : "";
      if (!title || !homepage) continue;
      const actors = Array.isArray(result.actors) ? result.actors : [];
      try {
        scenes.push(item(homepage, title, homepage, {
          media_type: "video",
          overview: clean_text(result.description) || null,
          release_date: parse_released(result.released),
          poster_path: result.mainImageSrcset ? srcset_by_width(result.mainImageSrcset)[0] : null,
          genres: [],
          production_companies: [{ id: null, name: STUDIOS[domain], logo_path: null, origin_country: null }],
          credits: {
            cast: actors
              .filter(actor => actor && clean(actor.name))
              .map((actor, order) => ({ id: null, name: clean(actor.name), character: null, order, profile_path: null })),
            crew: [],
          },
        }));
      } catch {
        // Skip rows the media model cannot represent.
      }
    }
    return scenes;
  });
}

async function scene_by_name(ctx, keyword) {
  const results = [];
  for (const domain of Object.keys(STUDIOS)) {
    results.push(...await search_domain(ctx, domain, keyword));
  }
  return results;
}

function positive_number(value, max) {
  const number = Number(value);
  if (!Number.isFinite(number) || number <= 0 || number > max) return null;
  return number;
}

export async function search(ctx) {
  const keyword = String(ctx.keyword || "").trim();
  if (!keyword) return [];
  return scene_by_name(ctx, keyword);
}

export async function url(ctx) {
  const source = String(ctx.url || "");
  if (!split_url(source)) throw new Error("不是受支持的站点");
  const scene = await scene_by_url(ctx, source);
  if (!scene) throw new Error("未找到场景");
  return scene;
}

export async function fragment(ctx) {
  const title = clean(String(ctx.title || ctx.filename || ""));
  if (!title) throw new Error("片段缺少标题");
  const scenes = await scene_by_name(ctx, title);
  if (!scenes.length) throw new Error("未找到匹配的场景");
  const best = scenes.find(scene => scene.title === title) || scenes[0];
  const scene = await scene_by_url(ctx, best.homepage);
  return scene || best;
}

export async function performer_url(ctx) {
  const source = String(ctx.url || "");
  const parts = split_url(source);
  if (!parts) throw new Error("不是受支持的站点");
  const [domain, actor_id] = parts;
  const data = await api_get(ctx, domain, "actor", { actorId: actor_id });
  if (!data || typeof data !== "object") throw new Error("未找到演员");
  const name = clean(data.name);
  if (!name) throw new Error("未找到演员");

  const urls = ["twitterLink", "instagramLink", "facebookLink"]
    .map(key => clean(data[key]))
    .filter(Boolean);
  const screenshots = Array.isArray(data.screenshots) ? data.screenshots : [];
  const image = screenshots.length && screenshots[0].galleryImgSrcSet
    ? srcset_by_width(screenshots[0].galleryImgSrcSet)[0] || null
    : null;

  let birth_date = null;
  if (data.birthDay) {
    try {
      birth_date = parse_date(String(data.birthDay), "2006-01-02");
    } catch {
      birth_date = null;
    }
  }

  return {
    id: source,
    name,
    aliases: [],
    urls,
    image,
    gender: domain === "tsvirtuallovers.com" ? "transgender_female" : "female",
    birth_date,
    death_date: null,
    ethnicity: null,
    country: clean(data.country) || null,
    eye_color: null,
    hair_color: null,
    height: positive_number(data.height, 300),
    weight: positive_number(data.weight, 1000),
    measurements: clean(data.cupSize) || null,
    tattoos: null,
    piercings: null,
    overview: clean_text(data.biography) || null,
  };
}
