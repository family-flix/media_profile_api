// SPDX-License-Identifier: AGPL-3.0-only
// Adapted from stashapp/CommunityScrapers scrapers/Fundorado/Fundorado.py.
// Upstream commit: 1564334cf827c97e9d5c0a247823b6eedac444ca.
// Upstream sha256: Fundorado.py 3af816b0a13fbdadad125ddd13a1a402e4628692bcb7c6a394cf39d0ec7ab8f3,
//                 Fundorado.yml 40499cc4bb642af77df7853d2b84ea84660ef8d4a14e10a4b43a60eb28495e1a.
// Modified: native QuickJS port of the Fundorado JSON video API, producing TMDB-style
// media details for scene-by-URL.
// Notes (limitations):
//   - Only the scene-by-URL entry point is ported; upstream has no search/details.
//   - The studio name lookup API is still queried on demand, but the upstream on-disk
//     `studio_cache.json` is not reproduced (there is no writable cache in the sandbox).
//   - Upstream nests network sites under a parent studio; production_companies has no
//     parent field, so only the child studio name is kept.
//   - Bulk-migrated videos only remember a release year (e.g. "2019"). The media model
//     requires a full ISO date, so no date is emitted for those videos.
import { dig, http, item, query } from "@media/core";

const API = "https://api.fundorado.com";
const CDN = "https://s01.uni73d.net";
const BIC_COLLECTION_ID = 2;

const HOSTS = [
  "analcheckups.com", "analyzedgirls.com", "assteenmouth.com", "bangteenpussy.com",
  "brutalinvasion.com", "cumaholicteens.com", "defiled18.com", "doubleteamedteens.com",
  "dreamteenshd.com", "drilledchicks.com", "fabsluts.com", "femdorado.com",
  "fundorado.com", "fundorado.de", "girlsgotcream.com", "hardcoreyouth.com",
  "jerk-offpass.com", "julia-reaves.com", "lezdorado.com", "littlehellcat.com",
  "maketeengape.com", "nightclub.eu", "nylonspunkjunkies.com", "nylonsweeties.com",
  "orgasmabuse.com", "rfmovies.com", "rubber-empire.com", "sapphofilms.com",
  "seductive18.com", "shegotsix.com", "spearteenpussy.com", "spermantino.com",
  "taworship.com", "teachmyass.com", "teenanalcasting.com", "teencoreclub.com",
  "teencorezine.com", "teendrillers.com", "teensgoporn.com", "teensnaturalway.com",
  "teenstryblacks.com", "texasbukkake.com", "tickleabuse.com", "tryteens.com",
  "vodeu.com", "weneednewtalents.com", "whiteteensblackcocks.com", "xcoreclub.com",
  "youngthroats.com",
];

// hostname -> [studio, parent]
const OWN_SITES = {
  "taworship.com": ["TA Worship", "United Content"],
  "texasbukkake.com": ["Texas Bukkake", "United Content"],
  "tickleabuse.com": ["Tickle Abuse", "United Content"],
  "orgasmabuse.com": ["Orgasm Abuse", "United Content"],
  "rfmovies.com": ["RF Studio", "United Content"],
  "femdorado.com": ["FemDorado", null],
  "lezdorado.com": ["LezDorado", null],
  "sapphofilms.com": ["Sappho Films", null],
  "teencoreclub.com": ["Teen Core Club", null],
  "assteenmouth.com": ["Ass Teen Mouth", "Teen Core Club"],
  "brutalinvasion.com": ["Brutal Invasion", "Teen Core Club"],
  "defiled18.com": ["Defiled 18", "Teen Core Club"],
  "doubleteamedteens.com": ["Double Teamed Teens", "Teen Core Club"],
  "girlsgotcream.com": ["Girls Got Cream", "Teen Core Club"],
  "maketeengape.com": ["Make Teen Gape", "Teen Core Club"],
  "teachmyass.com": ["Teach My Ass", "Teen Core Club"],
  "teenanalcasting.com": ["Teen Anal Casting", "Teen Core Club"],
  "tryteens.com": ["Try Teens", "Teen Core Club"],
  "whiteteensblackcocks.com": ["White Teens Black Cocks", "Teen Core Club"],
  "youngthroats.com": ["Young Throats", "Teen Core Club"],
  "analcheckups.com": ["Anal Checkups", "Teen Core Club"],
  "analyzedgirls.com": ["Analyzed Girls", "Teen Core Club"],
  "bangteenpussy.com": ["Bang Teen Pussy", "Teen Core Club"],
  "cumaholicteens.com": ["Cumaholic Teens", "Teen Core Club"],
  "drilledchicks.com": ["Drilled Chicks", "Teen Core Club"],
  "fabsluts.com": ["Fab Sluts", "Teen Core Club"],
  "hardcoreyouth.com": ["Hardcore Youth", "Teen Core Club"],
  "littlehellcat.com": ["Little Hellcat", "Teen Core Club"],
  "nylonsweeties.com": ["Nylon Sweeties", "Teen Core Club"],
  "seductive18.com": ["Seductive 18", "Teen Core Club"],
  "shegotsix.com": ["She Got Six", "Teen Core Club"],
  "spearteenpussy.com": ["Spear Teen Pussy", "Teen Core Club"],
  "spermantino.com": ["Spermantino", "Teen Core Club"],
  "teendrillers.com": ["Teen Drillers", "Teen Core Club"],
  "teensnaturalway.com": ["Teens Natural Way", "Teen Core Club"],
  "teenstryblacks.com": ["Teens Try Blacks", "Teen Core Club"],
  "weneednewtalents.com": ["We Need New Talents", "Teen Core Club"],
  "nylonspunkjunkies.com": ["Nylon Spunk Junkies", "XCoreClub"],
  "xcoreclub.com": ["XCoreClub", null],
  "dreamteenshd.com": ["Dreams-HD", "Teen Core Club"],
  "jerk-offpass.com": ["Jerk Off Pass", "Teen Core Club"],
  "teensgoporn.com": ["Teens Go Porn", "Teen Core Club"],
  "teencorezine.com": ["Teencore Zine", "Teen Core Club"],
  "rubber-empire.com": ["Rubber Empire", null],
  "julia-reaves.com": ["Julia Reaves", null],
};

// label -> [studio, parent]
const LABEL_STUDIOS = {
  "AnalyzedGirls.com": ["Analyzed Girls", "Teen Core Club"],
  "AssTeenMouth.com": ["Ass Teen Mouth", "Teen Core Club"],
  "BangTeenPussy.com": ["Bang Teen Pussy", "Teen Core Club"],
  "BrutalInvasion.com": ["Brutal Invasion", "Teen Core Club"],
  "CleanMyAss.com": ["Clean My Ass", "Teen Core Club"],
  "CumFilledThroat.com": ["Cum Filled Throat", "Teen Core Club"],
  "CumSumptionCocktail.com": ["Cum Sumption Cocktail", "Teen Core Club"],
  "CumaholicTeens.com": ["Cumaholic Teens", "Teen Core Club"],
  "Defiled18.com": ["Defiled 18", "Teen Core Club"],
  "DirtyBabySitter.com": ["Dirty Babysitter", "Teen Core Club"],
  "DoubleTeamedTeens.com": ["Double Teamed Teens", "Teen Core Club"],
  "DreamteensHD.com": ["Dreams-HD", "Teen Core Club"],
  "GirlsGotCream.com": ["Girls Got Cream", "Teen Core Club"],
  "HardcoreYouth.com": ["Hardcore Youth", "Teen Core Club"],
  "LittleHellcat.com": ["Little Hellcat", "Teen Core Club"],
  "MakeTeenGape.com": ["Make Teen Gape", "Teen Core Club"],
  "NylonSweeties.com": ["Nylon Sweeties", "Teen Core Club"],
  "Seductive18.com": ["Seductive 18", "Teen Core Club"],
  "Spermantino.com": ["Spermantino", "Teen Core Club"],
  "TeachMyAss.com": ["Teach My Ass", "Teen Core Club"],
  "TeenAnalCasting.com": ["Teen Anal Casting", "Teen Core Club"],
  "TeenDrillers.com": ["Teen Drillers", "Teen Core Club"],
  "TeenGina.com": ["Teen Gina", "Teen Core Club"],
  "TeensNaturalWay.com": ["Teens Natural Way", "Teen Core Club"],
  "TeensTryBlacks.com": ["Teens Try Blacks", "Teen Core Club"],
  "TryTeens.com": ["Try Teens", "Teen Core Club"],
  "WhiteTeensBlackCocks.com": ["White Teens Black Cocks", "Teen Core Club"],
  "YoungThroats.com": ["Young Throats", "Teen Core Club"],
  "TA Worship": ["TA Worship", "United Content"],
  "Texas Bukkake": ["Texas Bukkake", "United Content"],
  "Texas Bukkake 2022": ["Texas Bukkake", "United Content"],
  "RFVIDEOS": ["RF Studio", "United Content"],
  "Femdorado": ["FemDorado", null],
  "Sappho Films": ["Sappho Films", null],
  "Sappho Films New": ["Sappho Films", null],
  "Rubber Empire": ["Rubber Empire", null],
  "Rubber Empire New": ["Rubber Empire", null],
};

// label -> site hostname
const LABEL_SITES = {
  "TA Worship": "taworship.com",
  "Texas Bukkake": "texasbukkake.com",
  "Texas Bukkake 2022": "texasbukkake.com",
  "RFVIDEOS": "rfmovies.com",
  "Femdorado": "femdorado.com",
  "Sappho Films": "sapphofilms.com",
  "Sappho Films New": "sapphofilms.com",
  "Rubber Empire": "rubber-empire.com",
  "Rubber Empire New": "rubber-empire.com",
};

export const manifest = {
  id: "stash_fundorado", name: "Fundorado", version: "1.0.0",
  category: "adult", default_enabled: false,
  domains: [...HOSTS.flatMap(host => [host, `www.${host}`]), "api.fundorado.com"],
  capabilities: { media: ["url"] },
};

const SCENE_URL = /^https?:\/\/(?:www\.)?([\w.-]+)\/video\/(\d+)/;

function localized(field) {
  if (!field || typeof field !== "object") return "";
  if (field.en) return String(field.en);
  const values = Object.values(field);
  return values.length ? String(values[0] ?? "") : "";
}

function release_date(timestamp) {
  if (!timestamp) return null;
  const text = String(timestamp);
  const iso = /(?:Z|[+-]\d{2}:?\d{2})$/.test(text) ? text : `${text}Z`;
  const published = new Date(iso);
  if (Number.isNaN(published.getTime()) || published.getUTCFullYear() < 1970) return null;
  // Amsterdam publication dates are midnight local time; shift +2h so the UTC date
  // lands on the intended day regardless of daylight saving.
  const shifted = new Date(published.getTime() + 2 * 60 * 60 * 1000);
  const year = shifted.getUTCFullYear();
  const month = String(shifted.getUTCMonth() + 1).padStart(2, "0");
  const day = String(shifted.getUTCDate()).padStart(2, "0");
  return `${year}-${month}-${day}`;
}

function cover_image(video) {
  for (const kind of ["artwork", "artwork_f16", "cover"]) {
    const url = dig(video, kind, "original") || dig(video, kind, "large");
    if (url) return String(url).startsWith("http") ? String(url) : `${CDN}${url}`;
  }
  return null;
}

function labels_of(video) {
  return Array.isArray(video.labels) ? video.labels : [];
}

function label_studio(video) {
  for (const label of labels_of(video)) {
    const name = label && label.name;
    if (name && Object.hasOwn(LABEL_STUDIOS, name)) return LABEL_STUDIOS[name];
  }
  return null;
}

function own_studio(hostname, video) {
  return label_studio(video) || OWN_SITES[hostname] || null;
}

async function studio_name_from_id(ctx, studio_id) {
  const url = `${API}/api/meta/studiobyids?${query({ ss: String(studio_id) })}`;
  try {
    const results = JSON.parse(await http(ctx, url));
    return (Array.isArray(results) && results[0] && results[0].name) || null;
  } catch {
    return null;
  }
}

function canonical_host(hostname, video) {
  if (video.collection_id === BIC_COLLECTION_ID) return "teencoreclub.com";
  for (const label of labels_of(video)) {
    const name = label && label.name;
    if (name && Object.hasOwn(LABEL_SITES, name)) return LABEL_SITES[name];
  }
  return hostname;
}

function is_bulk_migrated(hostname, video) {
  const own = own_studio(hostname, video);
  if (!own) return false;
  const raw = dig(video, "studio", "name");
  return Boolean(raw) && String(raw).toLowerCase() !== own[0].toLowerCase();
}

async function studio_for(ctx, hostname, video) {
  const own = own_studio(hostname, video);
  if (own) return own[0];
  if (video.studio_id) {
    const name = await studio_name_from_id(ctx, video.studio_id);
    if (name) return String(name);
  }
  return null;
}

function scene_url(hostname, video) {
  const slug = video.slug == null ? "" : String(video.slug);
  return `https://${canonical_host(hostname, video)}/video/${video.id}/${slug}`;
}

export async function url(ctx) {
  const source = String(ctx.url || "");
  const match = SCENE_URL.exec(source);
  if (!match) throw new Error("不是受支持的影片 URL");
  const hostname = match[1].toLowerCase();
  if (!HOSTS.includes(hostname)) throw new Error("不是受支持的站点");

  const video_id = match[2];
  const payload = JSON.parse(await http(ctx, `${API}/api/videodetail/${video_id}`));
  const video = payload && payload.video;
  if (!video || video.id == null) throw new Error("未找到影片");

  const extra = {
    media_type: "video",
    catalog_number: video.id == null ? null : String(video.id),
    overview: localized(video.description) || null,
    release_date: is_bulk_migrated(hostname, video)
      ? null
      : release_date(video.publication_date),
    poster_path: cover_image(video),
    genres: (video.genres || []).map(genre => ({
      id: null, name: localized(genre && genre.title),
    })),
    production_companies: [],
    credits: {
      cast: (video.actors || []).map((actor, order) => ({
        id: null, name: String((actor && actor.name) || "").trim(), order,
        character: null, profile_path: null,
      })),
      crew: [],
    },
  };

  const studio = await studio_for(ctx, hostname, video);
  if (studio) extra.production_companies = [{ id: null, name: studio, logo_path: null, origin_country: null }];

  return item(video.id == null ? scene_url(hostname, video) : video.id, localized(video.title), scene_url(hostname, video), extra);
}
