// SPDX-License-Identifier: AGPL-3.0-only
// Adapted from stashapp/CommunityScrapers scrapers/ModelCentroAPI/ModelCentroAPI.py.
// Upstream commit: 1564334cf827c97e9d5c0a247823b6eedac444ca.
// Upstream sha256: ModelCentroAPI.py 648d74f4f6be3c27672f51b746c4aa93ca7fc11caedc1be46a1a32dad3dc5722,
//                 ModelCentroAPI.yml 58d986abb69c783942a30f4b7594294e509843fbbc0afc2bf5f731f1247d9252.
// Modified: native QuickJS port of the ModelCentro /sapi/ JSON API, with TMDB-style
// media output.
// Notes (limitations):
//   - Only sceneByURL is ported: the upstream scraper exposes no other entry point.
//   - Upstream caches API identification keys on disk for 24h; the sandbox keeps no
//     cross-request state, so the keys are re-fetched on every execution.
//   - The runner does not follow cross-origin redirects, so a bare host that redirects
//     to www (or vice versa) will fail; pass the URL on the host that serves it.
//   - Upstream returns an empty title when the API has none; item() requires a title,
//     so such scenes raise instead of returning a blank name.
import { dig, http, item, query } from "@media/core";

const USER_AGENT = "Mozilla/5.0 (Windows NT 10.0; Win64; x64; rv:79.0) Gecko/20100101 Firefox/79.0";

const HOSTS = [
  "aikoprincess.com",
  "amberlilyshow.com",
  "amberspanks.com",
  "americankitten.com",
  "anastasiagree.com",
  "anisyia.xxx",
  "arabellesplayground.com",
  "arinna-cum.com",
  "aussiexxxhookups.com",
  "bhalasada.com",
  "bigjohnnyxxx.com",
  "bohonude.art",
  "brandonlh.com",
  "brianaleecams.com",
  "brookelynnebriar.com",
  "carlhubaygay.xxx",
  "claradeemembers.com",
  "cospimps.com",
  "danidaniels.com",
  "darkwetdreemz.com",
  "deepsmashmedia.com",
  "denudeart.com",
  "dillionation.com",
  "erinelectra.com",
  "erospiration.com",
  "eroticcecelia.com",
  "euroslut.club",
  "facialcasting.com",
  "fallinlovia.com",
  "francescomalcom.com",
  "getyourkneesdirty.com",
  "ginagerson.xxx",
  "hentacles.com",
  "honeybarefeet.com",
  "hurricanefury.com",
  "immoralfantasy.com",
  "irenerouse.com",
  "jenysmith.net",
  "jerkoffwithme.com",
  "kacytgirl.com",
  "katrinporto.com",
  "kinkyrubberworld.com",
  "klubkelli.com",
  "krisskiss.com",
  "kyleenash.com",
  "lasublimexxx.com",
  "lilcandy.com",
  "lilumoon.com",
  "lilychey.com",
  "lonelymeow.com",
  "lornablu.net",
  "lynnasexworld.com",
  "masculinejason.com",
  "melenamariarya.com",
  "monstermalesprod.com",
  "mugursworld.com",
  "mylifeinmiami.com",
  "nancyace.com",
  "nataliek.xxx",
  "natashanice.com",
  "naughty-lada.com",
  "niarossxxx.com",
  "nikkojordan.com",
  "niksindian.com",
  "onedomproductions.com",
  "openlegsxxx.com",
  "pastelgoddess.com",
  "peccatriciproduzioni.com",
  "peghim.com",
  "platinumpuzzy.net",
  "porntugal.com",
  "psychohenessy.com",
  "puremolly.com",
  "pvgirls.com",
  "realagent.xxx",
  "rebeccalordproductions.com",
  "redbottomxxx.com",
  "rexringoxxx.xxx",
  "sabrinasabrokporn.com",
  "sallydangeloxxx.com",
  "sam38g.com",
  "samantalily.xxx",
  "santalatina.com",
  "shalinadevine.com",
  "shootingstar4u.me",
  "sirberusssanctum.net",
  "sluttywildthing.com",
  "southerncumsluts.com",
  "stefolino.com",
  "tahliaparis.com",
  "tanyatate.xxx",
  "theamofficial.com",
  "thiccvision.com",
  "ticklehotness.com",
  "trinetyguess.com",
  "vinaskyxxx.com",
  "womenwhosmoke.com",
  "xtcpov.com",
  "xxxotikangelzent.com"
];

const STUDIO_MAP = {
  "aikoprincess": "Aiko Moe",
  "amberlilyshow": "Amber Lily Show",
  "amberspanks": "Amber Spanks",
  "americankitten": "American Kitten",
  "anastasiagree": "Anastasia Gree",
  "anisyia.xxx": "Anisyia XXX",
  "arabellesplayground": "Arabelle's Playground",
  "arinna-cum": "Arinna Cum",
  "aussiexxxhookups": "Aussie XXX HookUps",
  "bhalasada": "Bhala Sada",
  "bigjohnnyxxx": "Big Johnny XXX",
  "bohonude.art": "Boho Nude Art",
  "brandonlh": "Brandon Lee Harrington",
  "brianaleecams": "Briana Lee Cams",
  "brookelynnebriar": "Brookelynne Briar",
  "carlhubaygay.xxx": "Carl Hubay Gay",
  "claradeemembers": "Clara Dee Members",
  "clubmaseratixxx": "Club Maserati XXX",
  "cospimps": "Cospimps",
  "danidaniels": "Dani Daniels",
  "darkwetdreemz": "DarkWetDreemz",
  "deepsmashmedia": "Deep Smash Media",
  "denudeart": "DenudeArt",
  "dillionation": "Dillio Nation",
  "erinelectra": "Erin Electra",
  "erospiration": "Erospiration",
  "eroticcecelia": "Erotic Cecelia",
  "euroslut.club": "Euro Slut",
  "facialcasting": "Facial Casting",
  "fallinlovia": "Fall In Lovia",
  "francescomalcom": "Francesco Malcom",
  "getyourkneesdirty": "Get Your Knees Dirty",
  "ginagerson.xxx": "Gina Gerson",
  "hentacles": "Hentacles",
  "honeybarefeet": "Miss Honey Barefeet",
  "hurricanefury": "Hurricane Fury",
  "immoralfantasy": "Immoral Fantasy",
  "irenerouse": "Irene Rouse",
  "jenysmith.net": "Jeny Smith",
  "jerkoffwithme": "Jerk Off With Me",
  "kacytgirl": "Sexy Kacy",
  "katrinporto": "Katrin Porto",
  "kinkyrubberworld": "Kinky Rubber World",
  "klubkelli": "Klub Kelli",
  "krisskiss": "Kriss Kiss",
  "kyleenash": "Kylee Nash",
  "lasublimexxx": "La Sublime",
  "lilcandy": "LilCandy",
  "lilumoon": "Lilu Moon",
  "lilychey": "Lily Chey",
  "lonelymeow": "LonelyMeow",
  "lornablu.net": "Lorna Blu",
  "lynnasexworld": "Lynna Sex World",
  "masculinejason": "Masculine Jason",
  "melenamariarya": "Melena Maria Rya",
  "miamaffia.xxx": "MiaMaffia.XXX",
  "monstermalesprod": "MonsterMales",
  "mugursworld": "Mugur Porn",
  "mylifeinmiami": "My Life In Miami",
  "nancyace": "Nancy Ace",
  "nataliek.xxx": "Natalie K",
  "natashanice": "Natasha Nice",
  "naughty-lada": "Naughty Lada",
  "niarossxxx": "Nia Ross XXX",
  "nikkojordan": "Nikko Jordan",
  "niksindian": "Niks Indian",
  "onedomproductions": "One Dom Productions",
  "openlegsxxx": "Open Legs",
  "pastelgoddess": "PastelGoddess",
  "peccatriciproduzioni": "Pecca Trici Produzioni",
  "peghim": "Peg Him",
  "platinumpuzzy.net": "Platinum Puzzy",
  "porntugal": "Porntugal",
  "psychohenessy": "Henessy",
  "puremolly": "Molly Pills",
  "pvgirls": "Porn Valley Girls",
  "realagent.xxx": "Real Agent",
  "rebeccalordproductions": "Rebecca Lord Productions",
  "redbottomxxx": "Red Bottom Productions",
  "rexringoxxx.xxx": "Rex Ringo",
  "sabrinasabrokporn": "Sabrina Sabrok Porn",
  "sallydangeloxxx": "City Girlz",
  "sam38g": "Samantha 38G",
  "samantalily.xxx": "Samanta Lily",
  "santalatina": "Santalatina",
  "shalinadevine": "Shalina Devine",
  "shootingstar4u.me": "Orgasmic Shooting Star",
  "sirberusssanctum.net": "Sir Berus's Sanctum",
  "sluttywildthing": "Slutty Wild Thing",
  "southerncumsluts": "Southern Cum Sluts",
  "stefolino": "Stefolino",
  "tahliaparis": "Tahlia Paris",
  "tanyatate.xxx": "Tanya Tate",
  "theamofficial": "Ass Monkey",
  "thiccvision": "ThiccVision",
  "ticklehotness": "Tickle Hotness",
  "trinetyguess": "Trinety Guess",
  "vinaskyxxx": "VinaSkyXXX",
  "womenwhosmoke": "Women Who Smoke",
  "xtcpov": "XTC POV",
  "xxxotikangelzent": "xXxOTIK ANGELZ"
};

const FIXED_PERFORMERS = {
  "amberlilyshow": [
    "Amber Lily"
  ],
  "amberspanks": [
    "Amber Spanks"
  ],
  "anastasiagree": [
    "Anastasia Gree"
  ],
  "anisyia.xxx": [
    "Anisyia"
  ],
  "arabellesplayground": [
    "Arabelle Raphael"
  ],
  "arinna-cum": [
    "Arinna Cum"
  ],
  "brianaleecams": [
    "Briana Lee"
  ],
  "brookelynnebriar": [
    "Brookelynne Briar"
  ],
  "claradeemembers": [
    "Clara Dee"
  ],
  "clubmaseratixxx": [
    "Maserati XXX"
  ],
  "danidaniels": [
    "Dani Daniels"
  ],
  "eroticcecelia": [
    "Cecelia"
  ],
  "fallinlovia": [
    "Eva Lovia"
  ],
  "francescomalcom": [
    "Francesco Malcom"
  ],
  "ginagerson.xxx": [
    "Gina Gerson"
  ],
  "honeybarefeet": [
    "Miss Honey Barefeet"
  ],
  "hurricanefury": [
    "Hurricane Fury"
  ],
  "irenerouse": [
    "Irene Rouse"
  ],
  "jenysmith.net": [
    "Jeny Smith"
  ],
  "kacytgirl": [
    "Kacy"
  ],
  "krisskiss": [
    "Kriss Kiss"
  ],
  "kyleenash": [
    "Kylee Nash"
  ],
  "lilcandy": [
    "Lil Candy"
  ],
  "lilumoon": [
    "Lilu Moon"
  ],
  "lilychey": [
    "Lily Chey"
  ],
  "lonelymeow": [
    "LonelyMeow"
  ],
  "lornablu.net": [
    "Lorna Blu"
  ],
  "lynnasexworld": [
    "Lynna Nilsson"
  ],
  "masculinejason": [
    "Jason Collins"
  ],
  "melenamariarya": [
    "Melena Maria Rya"
  ],
  "nancyace": [
    "Nancy Ace"
  ],
  "nataliek.xxx": [
    "Natalie K"
  ],
  "natashanice": [
    "Natasha Nice"
  ],
  "naughty-lada": [
    "Naughty Lada"
  ],
  "niarossxxx": [
    "Nia Ross"
  ],
  "nikkojordan": [
    "Nikko Jordan"
  ],
  "psychohenessy": [
    "Alina Henessy"
  ],
  "puremolly": [
    "Molly Pills"
  ],
  "rexringoxxx.xxx": [
    "Rex Ringo"
  ],
  "sabrinasabrokporn": [
    "Sabrina Sabrok"
  ],
  "sallydangeloxxx": [
    "Sally D'angelo"
  ],
  "sam38g": [
    "Samantha 38g"
  ],
  "samantalily.xxx": [
    "Samanta Lily"
  ],
  "shootingstar4u.me": [
    "Orgasmic Shooting Star"
  ],
  "tahliaparis": [
    "Tahlia Paris"
  ],
  "tanyatate.xxx": [
    "Tanya Tate"
  ],
  "trinetyguess": [
    "Trinety Guess"
  ],
  "vinaskyxxx": [
    "Vina Sky"
  ]
};

const DEFAULT_TAGS = {
  "anastasiagree": [
    "BBW",
    "Brown Hair (Female)",
    "Solo Female",
    "White Woman"
  ],
  "anisyia.xxx": [
    "Fake Tits",
    "Brown Hair (Female)",
    "Long Hair",
    "White Woman"
  ],
  "arabellesplayground": [
    "Big Tits",
    "Natural Tits",
    "White Woman"
  ],
  "arinna-cum": [
    "Blonde Hair (Female)",
    "White Woman"
  ],
  "bohonude.art": [
    "Softcore",
    "Solo Female"
  ],
  "brookelynnebriar": [
    "Brown Hair (Female)",
    "Natural Tits",
    "White Woman"
  ],
  "brianaleecams": [
    "Brown Hair (Female)",
    "Natural Tits",
    "White Woman",
    "Long Hair",
    "Natural Tits"
  ],
  "carlhubaygay.xxx": [
    "Mature",
    "Gay",
    "White Man"
  ],
  "claradeemembers": [
    "Brown Hair (Female)",
    "Natural Tits",
    "White Woman"
  ],
  "clubmaseratixxx": [
    "Brown Hair (Female)",
    "Natural Tits",
    "Big Tits",
    "Black Woman"
  ],
  "danidaniels": [
    "Brown Hair (Female)",
    "Natural Tits",
    "White Woman"
  ],
  "darkwetdreemz": [
    "Natural Tits",
    "Black Woman"
  ],
  "erinelectra": [
    "Natural Tits",
    "White Woman",
    "White Man",
    "Twosome (Straight)"
  ],
  "eroticcecelia": [
    "Solo Female",
    "Softcore"
  ],
  "facialcasting": [
    "Facial",
    "Cumshot"
  ],
  "getyourkneesdirty": [
    "Small Dick",
    "Cumshot",
    "White Man",
    "Blowjob"
  ],
  "ginagerson.xxx": [
    "Blonde Hair (Female)",
    "White Woman",
    "Natural Tits"
  ],
  "irenerouse": [
    "Brown Hair (Female)",
    "Long Hair",
    "White Woman",
    "Natural Tits",
    "Solo Female"
  ],
  "jenysmith.net": [
    "Brown Hair (Female)",
    "Long Hair",
    "White Woman",
    "Natural Tits"
  ],
  "kacytgirl": [
    "Blonde Hair (Female)",
    "Trans Woman",
    "White Woman"
  ],
  "klubkelli": [
    "Redistribution"
  ],
  "krisskiss": [
    "White Woman",
    "Brown Hair (Female)",
    "Long Hair"
  ],
  "kyleenash": [
    "Fake Tits",
    "Solo Female",
    "MILF",
    "White Woman"
  ],
  "lilcandy": [
    "White Woman",
    "Natural Tits"
  ],
  "lilumoon": [
    "White Woman",
    "Natural Tits",
    "Brown Hair (Female)",
    "Long Hair"
  ],
  "lilychey": [
    "White Woman",
    "Natural Tits",
    "Brown Hair (Female)",
    "Long Hair"
  ],
  "lonelymeow": [
    "Asian Woman",
    "Natural Tits",
    "Black Hair (Female)",
    "Long Hair"
  ],
  "lornablu.net": [
    "Mature",
    "Blonde Hair (Female)",
    "White Woman",
    "Natural Tits"
  ],
  "lynnasexworld": [
    "Blonde Hair (Female)",
    "White Woman",
    "Fake Tits"
  ],
  "masculinejason": [
    "Bald",
    "White Man",
    "Gay",
    "Tattoos"
  ],
  "melenamariarya": [
    "White Woman",
    "Natural Tits",
    "Brown Hair (Female)",
    "Long Hair"
  ],
  "miamaffia.xxx": [
    "Trans Woman",
    "White Woman",
    "Tattoos",
    "Long Hair"
  ],
  "nancyace": [
    "White Woman",
    "Blonde Hair (Female)",
    "Long Hair",
    "Natural Tits"
  ],
  "nataliek.xxx": [
    "White Woman",
    "Blonde Hair (Female)",
    "Long Hair",
    "MILF",
    "Natural Tits"
  ],
  "natashanice": [
    "White Woman",
    "Brown Hair (Female)",
    "Long Hair",
    "Natural Tits"
  ],
  "naughty-lada": [
    "White Woman",
    "Brown Hair (Female)",
    "MILF",
    "Big Tits",
    "Natural Tits"
  ],
  "niarossxxx": [
    "Black Woman",
    "Black Hair (Female)",
    "Natural Tits"
  ],
  "niksindian": [
    "South Asian Woman"
  ],
  "peccatriciproduzioni": [
    "Mature",
    "Brown Hair (Female)",
    "White Woman",
    "Natural Tits"
  ],
  "peghim": [
    "Pegging",
    "Toys",
    "Anal Toys",
    "Strap-on"
  ],
  "platinumpuzzy.net": [
    "BBW"
  ],
  "psychohenessy": [
    "White Woman",
    "Brown Hair (Female)",
    "Long Hair",
    "Natural Tits"
  ],
  "puremolly": [
    "White Woman",
    "Blonde Hair (Female)",
    "Long Hair",
    "Natural Tits"
  ],
  "rexringoxxx.xxx": [
    "Black Male"
  ],
  "sabrinasabrokporn": [
    "White Woman",
    "Blonde Hair (Female)",
    "Long Hair",
    "Fake Tits"
  ],
  "sallydangeloxxx": [
    "White Woman",
    "Blonde Hair (Female)",
    "Long Hair",
    "Fake Tits",
    "Mature"
  ],
  "sam38g": [
    "White Woman",
    "Red Head",
    "Long Hair",
    "Natural Tits",
    "Big Tits",
    "Solo Female"
  ],
  "samantalily.xxx": [
    "White Woman",
    "Big Tits",
    "Natural Tits"
  ],
  "santalatina": [
    "Latina Woman",
    "Black Hair (Female)",
    "Long Hair",
    "Natural Tits"
  ],
  "shalinadevine": [
    "White Woman",
    "Blonde Hair (Female)",
    "Long Hair",
    "Fake Tits"
  ],
  "shootingstar4u.me": [
    "White Woman",
    "Blonde Hair (Female)",
    "Natural Tits"
  ],
  "sirberusssanctum.net": [
    "Black Man",
    "Black Hair (Male)"
  ],
  "sluttywildthing": [
    "White Woman",
    "Brown Hair (Female)",
    "Long Hair",
    "Natural Tits"
  ],
  "tahliaparis": [
    "White Woman",
    "Fake Tits",
    "Blonde Hair (Female)"
  ],
  "tanyatate.xxx": [
    "White Woman",
    "Fake Tits",
    "Blonde Hair (Female)"
  ],
  "ticklehotness": [
    "Tickling"
  ],
  "trinetyguess": [
    "BBW",
    "Solo Female",
    "White Woman"
  ],
  "vinaskyxxx": [
    "Asian Woman",
    "Natural Tits",
    "Black Hair (Female)",
    "Long Hair"
  ],
  "womenwhosmoke": [
    "Smoking"
  ],
  "xtcpov": [
    "POV"
  ]
};

const TAGS_NEED_SPLITTING = [
  "rexringoxxx.xxx"
];

// The API answers on two methods depending on the URL shape: /scene/<id> is
// content.load, /product/<id> is the clip store which needs Store.getProductList.
const STORE_FIELDS = [
  "contentProduct.contentId.title",
  "contentProduct.contentId.description",
  "contentProduct.contentId.tags.alias",
  "contentProduct.contentId.sites.publishDate",
  "contentProduct.contentId._resources.primary.url",
];

export const manifest = {
  id: "stash_modelcentroapi", name: "ModelCentroAPI", version: "1.0.0",
  category: "adult", default_enabled: false,
  domains: HOSTS.flatMap(host => [host, `www.${host}`]),
  capabilities: { media: ["url"] },
};

function host_of(url) {
  const match = /^[A-Za-z][A-Za-z0-9+.-]*:\/\/([^/?#]+)/.exec(String(url));
  if (!match) throw new Error("invalid URL");
  return match[1].replace(/:\d+$/, "");
}

function site_of(host) {
  // Keyed on the site name as it appears in the URL, keeping non-.com TLDs.
  return String(host).replace(/www\./g, "").replace(/\.com/g, "");
}

function api_params(method, params) {
  return query({ _method: method, tz: "1", ...params });
}

async function api(ctx, domain, keys, method, params) {
  const url = `https://${domain}/sapi/${keys[0]}/${keys[1]}/${method}?${api_params(method, params)}`;
  let payload;
  try {
    const text = await http(ctx, url, {
      headers: { "User-Agent": USER_AGENT, Referer: `https://${domain}/` },
    });
    payload = JSON.parse(text);
  } catch {
    return null;
  }
  if (!payload || !payload.status) return null;
  return payload.response ?? null;
}

async function extract_keys(ctx, page_url) {
  let page;
  try {
    page = await http(ctx, page_url, { headers: { "User-Agent": USER_AGENT } });
  } catch {
    return null;
  }
  const init = /_fox_init([\s\S]+?)<\/script>/.exec(page);
  if (!init) return null;
  const key1 = /ah":"([a-zA-Z0-9_-]+)"/.exec(init[1]);
  const key2 = /aet":(\d+),"/.exec(init[1]);
  if (!key1 || !key2) return null;
  // The first key is stored reversed in the page.
  return [key1[1].split("").reverse().join(""), key2[1]];
}

async function keys_for(ctx, domain, page_url) {
  return (await extract_keys(ctx, `https://${domain}/`)) || (await extract_keys(ctx, page_url));
}

async function load_scene(ctx, domain, keys, scene_id) {
  const response = await api(ctx, domain, keys, "content.load", {
    "filter[id][fields][0]": "id",
    "filter[id][values][0]": scene_id,
    "transitParameters[v1]": "ykYa8ALmUD",
    "transitParameters[preset]": "scene",
  });
  return dig(response || {}, "collection", 0);
}

async function load_store_product(ctx, domain, keys, product_id) {
  const params = {
    limit: "1",
    "filter[id][fields][0]": "id",
    "filter[id][values][0]": product_id,
    "metaFields[contentProduct][contentId][resources][primary]": "primary..origin",
  };
  STORE_FIELDS.forEach((field, index) => { params[`fields[${index}]`] = field; });
  const response = await api(ctx, domain, keys, "Store.getProductList", params);
  const wrapped = dig(response || {}, "collection", 0, "contentProduct", "collection") || {};
  const contents = dig(Object.values(wrapped)[0] || {}, "contentId", "collection") || {};
  const first = Object.entries(contents)[0];
  if (!first) return null;
  return { content: first[1], content_id: first[0] };
}

async function store_listing_date(ctx, domain, keys, product_id) {
  // The API only returns listedAt when no fields are requested.
  const response = await api(ctx, domain, keys, "Store.getProductList", {
    limit: "1",
    "filter[id][fields][0]": "id",
    "filter[id][values][0]": product_id,
  });
  const listed = dig(response || {}, "collection", 0, "listedAt");
  return listed == null ? null : new Date(Number(listed) * 1000).toISOString().slice(0, 10);
}

async function performers_for(ctx, domain, keys, content_id, site) {
  const response = await api(ctx, domain, keys, "model.getModelContent", {
    "fields[0]": "modelId.stageName",
    "transitParameters[contentId]": content_id,
  });
  const performers = [];
  for (const entry of Object.values(dig(response || {}, "collection") || {})) {
    for (const model of Object.values(dig(entry, "modelId", "collection") || {})) {
      const name = model && model.stageName;
      if (name) performers.push({ name: String(name).trim() });
    }
  }
  const seen = new Set(performers.map(performer => performer.name.toLowerCase()));
  for (const name of FIXED_PERFORMERS[site] || []) {
    if (!seen.has(name.toLowerCase())) performers.push({ name });
  }
  return performers;
}

function tags_for(content, site) {
  let aliases = [];
  for (const tag of Object.values(dig(content, "tags", "collection") || {})) {
    if (tag && tag.alias) aliases.push(tag.alias);
  }
  // One studio returns every tag as a single space-separated blob.
  if (TAGS_NEED_SPLITTING.includes(site)) aliases = aliases.flatMap(alias => alias.split(" "));
  const out = [];
  const seen = new Set();
  for (const raw of [...aliases, ...(DEFAULT_TAGS[site] || [])]) {
    const name = String(raw).trim();
    if (name && !seen.has(name.toLowerCase())) {
      seen.add(name.toLowerCase());
      out.push(name);
    }
  }
  return out;
}

function release_date_of(content, content_id) {
  const published = dig(content, "sites", "collection", content_id, "publishDate");
  if (published == null) return null;
  const text = String(published);
  return /^\d{4}-\d{2}-\d{2}/.test(text) ? text.slice(0, 10) : null;
}

export async function url(ctx) {
  const source = String(ctx.url || "");
  const host = host_of(source);
  if (!HOSTS.includes(host) && !HOSTS.includes(host.replace(/^www\./, ""))) {
    throw new Error("unsupported host");
  }
  const site = site_of(host);
  const match = /\/(\d+)\/*/.exec(source);
  if (!match) throw new Error("URL is missing a numeric content ID");
  const keys = await keys_for(ctx, host, source);
  if (!keys) throw new Error("could not find API identification");

  const object_id = match[1];
  const is_product = source.includes("/product/");
  let content;
  let content_id;
  if (is_product) {
    const resolved = await load_store_product(ctx, host, keys, object_id);
    if (!resolved) throw new Error("未找到影片");
    content = resolved.content;
    content_id = resolved.content_id;
  } else {
    content = await load_scene(ctx, host, keys, object_id);
    if (!content) throw new Error("未找到影片");
    content_id = object_id;
  }

  const performers = await performers_for(ctx, host, keys, content_id, site);
  let release_date = release_date_of(content, content_id);
  // Store-only content has no publishDate: the listing date is the closest thing.
  if (is_product && !release_date) release_date = await store_listing_date(ctx, host, keys, object_id);

  const studio = STUDIO_MAP[site] || site;
  const extra = {
    media_type: "video",
    catalog_number: null,
    overview: String(content.description || "").trim() || null,
    release_date,
    poster_path: dig(content, "_resources", "primary", 0, "url") || null,
    genres: tags_for(content, site).map(name => ({ id: null, name })),
    production_companies: [{ id: null, name: studio, logo_path: null, origin_country: null }],
    credits: {
      cast: performers.map((performer, order) => ({
        id: null, name: performer.name, order, character: null, profile_path: null,
      })),
      crew: [],
    },
  };
  return item(content_id, String(content.title || "").trim(), source, extra);
}
