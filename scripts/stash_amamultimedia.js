// SPDX-License-Identifier: AGPL-3.0-only
// Adapted from stashapp/CommunityScrapers scrapers/AMAMultimedia/scrape.py.
// Upstream commit: 1564334cf827c97e9d5c0a247823b6eedac444ca.
// Upstream sha256: scrape.py df0150ae24f96a88d4b37d7c7976924674d91c3a64a9687996446d9215998364,
//                 AMAMultimedia.yml 573c6d8604aef1de5359dda7e8b95a489914c41a7870f5f89a297c634c640916.
// Modified: native QuickJS port of the AMA Multimedia release JSON API, producing
// TMDB-style media details for scene-by-URL.
// Notes (limitations):
//   - Only the scene-by-URL entry point is ported; upstream has no search/details.
//   - Upstream nests each site under a network parent (Fuck You Cash / Gay Room / PORN+ /
//     Porn Pros); production_companies has no parent field, so only the child name is kept.
//   - Upstream records performer gender; this model's credits.cast has no gender field, so
//     it is dropped.
//   - Upstream emits multiple site URLs when one scene is cross-listed; this model keeps a
//     single homepage (the first computed URL, else the input URL).
import { dig, http, item } from "@media/core";

const HOSTS = [
  "anal4k.com", "baeb.com", "bathhousebait.com", "bbcpie.com",
  "boysdestroyed.com", "castingcouch-x.com", "creepypa.com", "cum4k.com",
  "damnthatsbig.com", "exotic4k.com", "facials4k.com", "fantasyhd.com",
  "gaycastings.com", "gaycreeps.com", "gayroom.com", "gayviolations.com",
  "girlcum.com", "holed.com", "lubed.com", "manroyale.com",
  "massagebait.com", "menpov.com", "mom4k.com", "momcum.com",
  "myveryfirsttime.com", "nannyspy.com", "officecock.com", "outhim.com",
  "passion-hd.com", "pornplus.com", "pornpros.com", "pornprosnetwork.com",
  "povd.com", "puremature.com", "showerbait.com", "spyfam.com",
  "strippers4k.com", "thickandbig.com", "tiny4k.com", "wetvr.com",
];

const STUDIO_HIERARCHY = {
  "Fuck You Cash": {
    "anal-4k": "Anal 4K",
    "bbc-pie": "BBC Pie",
    "casting-couch-x": "Casting Couch X",
    "cum4k": "Cum4K",
    "exotic4k": "Exotic4K",
    "facials4k": "Facials4K",
    "fantasy-hd": "Fantasy HD",
    "girlcum": "GirlCum",
    "holed": "Holed",
    "lubed": "Lubed",
    "mom-4k": "Mom 4K",
    "my-very-first-time": "My Very First Time",
    "nannyspy": "NannySpy",
    "passion-hd": "Passion-HD",
    "povd": "POVD",
    "pure-mature": "Pure Mature",
    "spyfam": "SpyFam",
    "strippers4k": "Strippers4K",
    "tiny4k": "Tiny4K",
    "wetvr": "WetVR",
  },
  "Gay Room": {
    "bathhousebait": "Bath House Bait",
    "boysdestroyed": "Boys Destroyed",
    "damnthatsbig": "Damn That's Big",
    "gaycastings": "Gay Castings",
    "gaycreeps": "Gay Creeps",
    "gayviolations": "Gay Violations",
    "manroyale": "Man Royale",
    "massagebait": "Massage Bait",
    "menpov": "Men POV",
    "officecock": "Office Cock",
    "outhim": "Out Him",
    "showerbait": "Shower Bait",
    "thickandbig": "Thick and Big",
  },
  "PORN+": {
    "asians-exploited": "Asians Exploited",
    "bbc-povd": "BBC POVD",
    "bikini-splash": "Bikini Smash",
    "boobs4k": "Boobs 4K",
    "caged-sex": "Caged Sex",
    "creepy-pa": "Creepy PA",
    "double-trouble": "Double Trouble",
    "facials-galore": "Facials Galore",
    "game-on": "Game On",
    "girl-stream": "gIRL Stream",
    "glory-hole-4k": "Glory Hole 4K",
    "him-vs-her": "Him VS Her",
    "kinky-sluts-4k": "Kinky Sluts 4K",
    "momcum": "Mom Cum",
    "p2p-marketplace": "Penis To Pussy Marketplace",
    "passion-fuck": "Passion Fuck",
    "pornstars-in-cars": "Pornstars in Cars",
    "property-exploits": "Property Exploits",
    "public-pickup": "Public Pickup",
    "rv-adventures": "RV Adventures",
    "school-of-cock": "School of Cock",
    "sexercise": "Sexercise",
    "shower-4k": "Shower 4K",
    "squirt-bomb": "Squirt Bomb",
    "strip-club-tryouts": "Strip Club Tryouts",
    "throat-creampies": "Throat Creampies",
    "waxxxed": "WaXXXed",
    "zoom-pov": "Zoom POV",
  },
  "Porn Pros": {
    "18yearsold": "18 Years Old",
    "40ozbounce": "40oz Bounce",
    "cockcompetition": "Cock Competition",
    "crueltyparty": "Cruelty Party",
    "cumshotsurprise": "Cumshot Surprise",
    "deepthroatlove": "Deep Throat Love",
    "disgraced18": "Disgraced 18",
    "eurohumpers": "Euro Humpers",
    "flexiblepositions": "Flexible Positions",
    "freaksofboobs": "Freaks of Boobs",
    "freaksofcock": "Freaks of Cock",
    "jurassiccock": "Jurassic Cock",
    "massagecreep": "Massage Creep",
    "pimpparade": "Pimp Parade",
    "publicviolations": "Public Violations",
    "realexgirlfriends": "Real Ex Girlfriends",
    "shadypi": "Shady PI",
    "squirtdisgrace": "Squirt Disgrace",
    "teenbff": "Teen BFF",
  },
};

// slug -> list of site prefixes used to build canonical /video/ URLs.
const SITE_MAP = {};
for (const slug of Object.keys(STUDIO_HIERARCHY["Fuck You Cash"])) SITE_MAP[slug] = [slug.replace(/-/g, "")];
for (const slug of Object.keys(STUDIO_HIERARCHY["Porn Pros"])) SITE_MAP[slug] = ["pornpros"];
for (const slug of Object.keys(STUDIO_HIERARCHY["PORN+"])) SITE_MAP[slug] = ["pornplus"];
for (const slug of Object.keys(STUDIO_HIERARCHY["Gay Room"])) SITE_MAP[slug] = ["gayroom", slug];
SITE_MAP["casting-couch-x"] = ["castingcouch-x"];
SITE_MAP["passion-hd"] = ["passion-hd"];
SITE_MAP["creepy-pa"] = ["pornplus", "creepypa"];
SITE_MAP["momcum"] = ["pornplus", "momcum"];

export const manifest = {
  id: "stash_amamultimedia", name: "AMA Multimedia", version: "1.0.0",
  category: "adult", default_enabled: false,
  domains: HOSTS.flatMap(host => [host, `www.${host}`]),
  capabilities: { media: ["url"] },
};

const SCENE_URL = /^(https?):\/\/([^/?#]+)(\/[^?#]*)/;

function find_studio(slug) {
  if (!slug) return null;
  for (const [parent, children] of Object.entries(STUDIO_HIERARCHY)) {
    if (Object.hasOwn(children, slug)) return { name: children[slug], parent };
  }
  return null;
}

function studio_slug(raw) {
  const site = dig(raw, "site", "slug");
  return find_studio(site) ? site : dig(raw, "sponsor", "cachedSlug");
}

function scene_urls(raw, source) {
  const slug = dig(raw, "cachedSlug");
  const site_slug = studio_slug(raw);
  if (!slug || !site_slug) return [source];
  const sites = SITE_MAP[site_slug] || [site_slug];
  return sites.map(site => `https://${site}.com/video/${slug}`);
}

function url_path(value) {
  const match = /^[A-Za-z][A-Za-z0-9+.-]*:\/\/[^/?#]*(\/[^?#]*)?/.exec(String(value));
  return match && match[1] ? match[1].replace(/^\/+|\/+$/g, "") : "";
}

function cover_image(raw) {
  const images = [raw.posterUrl, raw.thumbUrl, ...(Array.isArray(raw.thumbUrls) ? raw.thumbUrls : [])];
  for (const image of images) {
    if (image && url_path(image)) return String(image).split("?")[0];
  }
  return null;
}

function release_date(value) {
  if (!value) return null;
  const text = String(value);
  const match = /^(\d{4}-\d{2}-\d{2})/.exec(text);
  if (match) return match[1];
  const parsed = new Date(text);
  if (Number.isNaN(parsed.getTime())) return null;
  const month = String(parsed.getUTCMonth() + 1).padStart(2, "0");
  const day = String(parsed.getUTCDate()).padStart(2, "0");
  return `${parsed.getUTCFullYear()}-${month}-${day}`;
}

export async function url(ctx) {
  const source = String(ctx.url || "");
  const match = SCENE_URL.exec(source);
  if (!match) throw new Error("不是受支持的影片 URL");
  const hostname = match[2].toLowerCase();
  if (!HOSTS.includes(hostname)) throw new Error("不是受支持的站点");

  const slug = match[3].split("/").filter(Boolean).pop().toLowerCase();
  if (!slug) throw new Error("URL 缺少影片 slug");
  const api_url = `${match[1]}://${match[2]}/api/releases/${slug}`;
  const raw = JSON.parse(await http(ctx, api_url, { headers: { "x-site": hostname } }));

  const urls = scene_urls(raw, source);
  const studio = find_studio(studio_slug(raw));
  const studio_name = studio ? studio.name : dig(raw, "sponsor", "name");
  const extra = {
    media_type: "video",
    catalog_number: null,
    overview: raw.description == null ? null : String(raw.description).trim(),
    release_date: release_date(raw.releasedAt),
    poster_path: cover_image(raw),
    genres: (raw.tags || []).map(tag => ({ id: null, name: String(tag).replace(/_/g, " ") })),
    production_companies: studio_name
      ? [{ id: null, name: String(studio_name), logo_path: null, origin_country: null }]
      : [],
    credits: {
      cast: (raw.actors || []).map((actor, order) => ({
        id: null, name: String((actor && actor.name) || "").trim(), order,
        character: null, profile_path: null,
      })),
      crew: [],
    },
  };
  return item(dig(raw, "cachedSlug") || slug, raw.title, urls[0], extra);
}
