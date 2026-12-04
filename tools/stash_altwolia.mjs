#!/usr/bin/env node
// Emits native QuickJS scripts for the 34 sites that upstream scrapes through the
// shared `scrapers/Altwolia` Algolia client (Python wrappers plus the seven
// YAML-only rules that call `Altwolia/scrape.py` directly).
// Run with: node tools/stash_altwolia.mjs
//
// The shared Algolia client itself lives in `src/runtime/core.js` (exported as
// `altwolia`); each generated file only carries the per-site studio/url
// postprocess functions and the retired sub-site list.
import { createHash } from "node:crypto";
import { readFileSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const upstream = process.env.UPSTREAM || "/tmp/cs/scrapers";
const COMMIT = "1564334cf827c97e9d5c0a247823b6eedac444ca";

const MEDIA_ALL = ["search", "fragment", "url"];
const GAL_ALL = ["url", "fragment"];
const GAL_URL = ["url"];
const PERF_ALL = ["search", "fragment", "url"];

const SITES = [
  {
    id: "activeduty", name: "Active Duty", source: "ActiveDuty/ActiveDuty.py", site: "activeduty",
    caps: { media: MEDIA_ALL, gallery: GAL_ALL, performer: PERF_ALL }, retired: [],
    helpers: String.raw`
const OWN_STUDIO = { name: "Active Duty", parent: { name: "Alpha Studio Group" } };
function activeduty(obj, raw) {
  if (raw.sitename === "activeduty") {
    return replace_all(obj, "studio", s => ({ ...s, ...OWN_STUDIO }));
  }
  const name = dig(raw, "mainChannel", "name");
  if (name) return replace_all(obj, "studio", s => ({ ...s, name }));
  return obj;
}
function activedutyPerformer(obj, raw) {
  const url = altwolia.hub_performer_url(raw, SITE, "asgmax");
  if (url) obj.urls = [url];
  return obj;
}`,
    scene: "activeduty", gallery: "activeduty", performer: "activedutyPerformer",
  },
  {
    id: "adulttime", name: "Adult Time", source: "AdultTime/AdultTime.py", site: "girlsway",
    caps: { media: MEDIA_ALL, gallery: GAL_ALL, performer: PERF_ALL }, retired: [],
    helpers: String.raw`
const MEMBERS_HOST = "members.adulttime.com";
const CHANNEL_NAME_MAP = {
  "Adam And Eve Pictures": "Adam & Eve Pictures", Addicted2Girls: "Addicted 2 Girls",
  "Age & Beauty": "Age and Beauty", "Black Money Erotica": "Adult Time x Black Money Erotica",
  "Bratty Sis": "Adult Time x Bratty Sis", "Chaos Men": "ChaosMen",
  "Cuck Hunter": "Adult Time x Cuck Hunter", "Deepthroat Frenzy": "Deep Throat Frenzy",
  "F.U.T.A. Sentai Squad": "F.U.T.A Sentai Squad", Frameleaks: "Adult Time x Frameleaks",
  "Gay Hoopla": "GAYHOOPLA", "GenderX Films": "GenderXFilms", GotFilled: "Got Filled",
  Heteroflexible: "HeteroFlexible", "Holy Matri-Moly": "Holy Matri-moly!",
  "Horny Household": "Adult Time x Horny Household", "Hussie Pass": "Adult Time x Hussie Pass",
  "It'sPOV": "It's POV", "JOI Mom": "J.O.I Mom", "Lady Lazarus": "Adult Time x Lady Lazarus",
  LesbianX: "Adult Time x LesbianX", LucidFlix: "Adult Time x LucidFlix", "Luke's POV": "LukesPOV",
  "Lust Reality": "LustReality", "Mommy\u2019s Boy": "Mommy's Boy",
  "Mother Fucker XXX": "Motherfucker XXX", "Mr. Lucky POV": "Mr. LuckyPOV", "Naked Sword": "NakedSword",
  "Nubiles Porn Network": "Nubiles Porn (Network)", Only3X: "Only 3x", "Only3X VR": "Only 3x VR",
  PEGHIM: "Peg Him", "Pure TS": "PureTS", "Raw Attack": "RawAttack", "Real Hot VR": "RealHotVR",
  SinfulXXX: "Sinful XXX", Slayed: "Adult Time x Slayed", "SugarBabes TV": "Sugar Babes.TV",
  "Taboo Heat": "Adult Time x Taboo Heat", "Tough Love X": "ToughLoveX", "TS POV": "TSPOV",
  TSVirtualLovers: "TS Virtual Lovers", "Virtual Real Gay": "VirtualRealGay",
  "Virtual Real Porn": "VirtualRealPorn", "Virtual Real Trans": "VirtualRealTrans",
  VirtualXPorn: "Virtual X Porn", Vixen: "Adult Time x Vixen", "VR Sexperts": "VRSexperts",
};
const SERIE_NAME_MAP = {
  "20 Questions": "20 Random Questions With", Oopsie: "Oopsie!", "Transfixed Muses": "Transfixed",
};
const SITE_MAP = {
  AdultTimePilots: "Adult Time Pilots", agentredgirl: "Agent Red Girl", asmrfantasy: "ASMR Fantasy",
  bethecuck: "Be the Cuck", devilstgirls: "Devil's Tgirls", girlsunderarrest: "Girls Under Arrest",
  "grinders-channel": "Grinders", "howwomenorgasm-channel": "How Women Orgasm",
  "officemsconduct-channel": "Transfixed", SuperHornyFunTime: "Super Horny Fun Time",
};
const SITENAME_PRETTY_MAP = { Devilstgirls: "Devil's Tgirls" };
const SERIE_STUDIOS = new Set([
  ...Object.keys(SERIE_NAME_MAP), "Accidental Gangbang", "Casey: A True Story", "Daddy's Girl",
  "Feed Me", "Future Darkly", "Go Stuck Yourself", "How Women Orgasm", "LeTS Be Bad",
  "Mommy's Boy", "Oopsie", "Perspective", "Poly Family Life", "Sister Trick",
  "Sweet Sweet Sally Mae", "Teen Overload", "Teenage Lesbian", "The Mike and Joanna Show",
  "Tomboyish", "Up Close", "Up Close VR", "Women's World",
]);
const SITENAME_STUDIOS = new Set([...Object.keys(SITENAME_PRETTY_MAP), "Devil's Film", "Transfixed"]);
const PUBLIC_DOMAINS = new Set([
  "21naturals", "21sextreme", "21sextury", "accidentalgangbang", "ageandbeauty", "agentredgirl",
  "allgirlmassage", "analteenangels", "asmrfantasy", "assholefever", "devilsfilm",
  "devilsfilmparodies", "devilsgangbangs", "devilstgirls", "dpfanatics", "fantasymassage",
  "femalesubmission", "femboyish", "footsiebabes", "futaworld", "getupclose", "girlstryanal",
  "girlsunderarrest", "girlsway", "givemeteens", "hairyundies", "hentaisexschool", "heteroflexible",
  "isthisreal", "jerk-buddies", "joymii", "ladygonzo", "lezbebad", "lezcuties", "massage-parlor",
  "milkingtable", "mixedx", "modeltime", "moderndaysins", "mommysboy", "mommysgirl", "nudefightclub",
  "nurumassage", "oopsie", "oopsieanimated", "outofthefamily", "peternorth", "prettydirty",
  "puretaboo", "sistertrick", "soapymassage", "thebrats", "transfixed", "trickyspa", "truelesbian",
  "upclosevr", "vivid", "webyoung", "welikegirls", "wheretheboysarent", "whiteghetto",
]);
const SITE_ALIASES = { "futaworld-at": "futaworld" };
const NETWORK_PARENTS = {
  "21 Naturals": "21 Naturals (Network)", "21 Sextreme": "21 Sextreme (Network)",
  "21 Sextury": "21 Sextury (Network)", "Adult Time Originals": "Adult Time Originals",
  AgentRedGirl: "Adult Time (Network)", "Blow Me POV": "Pegas Productions",
  "Devil's Film": "Devil's Film (Network)", "Fame Digital": "Fame Digital",
  "Fantasy Massage": "Fantasy Massage (Network)", "Girlfriends Films": "Girlfriends Films",
  Girlsway: "Girlsway (Network)", Heteroflexible: "Adult Time Originals",
  Joymii: "Adult Time (Network)", MixedX: "Adult Time (Network)", "Model Time": "Adult Time (Network)",
  ModernDaySins: "Adult Time Originals", "Pure Taboo": "Adult Time Originals",
  Transfixed: "Adult Time Originals", Vivid: "Vivid",
};
function determineStudio(raw) {
  const available = raw.availableOnSite || [];
  const main = dig(raw, "mainChannel", "name");
  const serie = raw.serie_name;
  const pretty = raw.sitename_pretty;
  if (SERIE_STUDIOS.has(serie)) return Object.prototype.hasOwnProperty.call(SERIE_NAME_MAP, serie) ? SERIE_NAME_MAP[serie] : serie;
  const siteMatch = available.find(s => Object.prototype.hasOwnProperty.call(SITE_MAP, s));
  if (siteMatch !== undefined) return Object.prototype.hasOwnProperty.call(SITE_MAP, siteMatch) ? SITE_MAP[siteMatch] : siteMatch;
  if (raw.network_name === "Adult Time Films") return raw.network_name;
  if (SITENAME_STUDIOS.has(pretty)) return Object.prototype.hasOwnProperty.call(SITENAME_PRETTY_MAP, pretty) ? SITENAME_PRETTY_MAP[pretty] : pretty;
  if (main) return Object.prototype.hasOwnProperty.call(CHANNEL_NAME_MAP, main) ? CHANNEL_NAME_MAP[main] : main;
  return null;
}
function determineParent(raw, studioName) {
  const parent = NETWORK_PARENTS[raw.network_name || ""];
  if (!parent) return null;
  return parent === studioName ? null : parent;
}
function publicUrl(raw) {
  const sitename = raw.sitename;
  const domain = (raw.availableOnSite || [])
    .map(s => String(s).toLowerCase())
    .map(s => SITE_ALIASES[s] || s)
    .find(s => PUBLIC_DOMAINS.has(s));
  if (!sitename || !domain) return null;
  const urlTitle = raw.url_title;
  if (raw.clip_id && urlTitle) return "https://www." + domain + ".com/en/video/" + sitename + "/" + urlTitle + "/" + raw.clip_id;
  if (raw.movie_id && urlTitle) return "https://www." + domain + ".com/en/movie/" + urlTitle + "/" + raw.movie_id;
  if (raw.set_id && urlTitle) return "https://www." + domain + ".com/en/photo/" + urlTitle + "/" + raw.set_id;
  return null;
}
function adulttime(obj, raw) {
  const override = determineStudio(raw);
  obj = replace_all(obj, "studio", studio => {
    let out = override ? { ...studio, name: override } : { ...studio };
    const parent = determineParent(raw, out.name);
    if (parent) out = { ...out, parent: { name: parent } };
    return out;
  });
  const sitename = raw.sitename;
  function toMembers(url) {
    const m = /^(https?):\/\/([^/?#]+)([^?#]*)([\s\S]*)$/.exec(String(url));
    if (!m) return url;
    let path = m[3] || "";
    const marker = "/en/video/";
    if (sitename && path.indexOf(marker) !== -1) {
      const at = path.indexOf(marker) + marker.length;
      const head = path.slice(0, at);
      const tail = path.slice(at);
      const slash = tail.indexOf("/");
      const rest = slash === -1 ? "" : tail.slice(slash + 1);
      path = head + sitename + "/" + rest;
    }
    return m[1] + "://" + MEMBERS_HOST + path + (m[4] || "");
  }
  obj = replace_all(obj, "urls", toMembers);
  if ((!obj.urls || !obj.urls.length) && sitename && raw.clip_id) {
    const urlTitle = raw.url_title || "";
    obj = { ...obj, urls: ["https://" + MEMBERS_HOST + "/en/video/" + sitename + "/" + urlTitle + "/" + raw.clip_id] };
  }
  const link = publicUrl(raw);
  if (link && obj.urls && obj.urls.length) obj = { ...obj, urls: [link].concat(obj.urls) };
  if (obj.urls && obj.urls.length) obj = { ...obj, urls: Array.from(new Set(obj.urls)) };
  return obj;
}`,
    scene: "adulttime", gallery: "adulttime", performer: "adulttime",
  },
  {
    id: "asgmax", name: "ASGMax", source: "ASGMax/ASGMax.py", site: "asgmax",
    caps: { media: MEDIA_ALL, gallery: null, performer: PERF_ALL }, retired: ["asgmaxpartners"],
    helpers: String.raw`
const OWN_BRANDS = new Set(["ASGmax", "ASGmax Films"]);
const OWN_PARENT = "Alpha Studio Group";
const PARTNERS = "ASGmax Partners";
const NOT_A_STUDIO = new Set(["On The Set", "Bonus Content"]);
function determineStudio(raw) {
  const network = String(raw.studio_name || "").trim();
  let channel = String(dig(raw, "mainChannel", "name") || "").trim();
  if (NOT_A_STUDIO.has(channel)) channel = "";
  if (OWN_BRANDS.has(network)) {
    const name = channel || (network === "ASGmax" ? "ASGmax Originals" : network);
    return { name, parent: { name: OWN_PARENT } };
  }
  if (!channel || dig(raw, "mainChannel", "type") === "network") return network ? { name: network } : null;
  if (!network || network === channel || network === PARTNERS) return { name: channel };
  return { name: channel, parent: { name: network } };
}
function asgmax(obj, raw) {
  const studio = determineStudio(raw);
  if (studio) obj = replace_all(obj, "studio", s => ({ ...s, ...studio }));
  return obj;
}
function asgmaxScene(obj, raw) {
  return retiredOwnUrl(asgmax(obj, raw), raw);
}`,
    scene: "asgmaxScene", gallery: null, performer: null,
  },
  {
    id: "biphoria", name: "Biphoria", source: "Biphoria/Biphoria.yml", site: "biphoria",
    caps: { media: MEDIA_ALL, gallery: GAL_URL, performer: null }, retired: [],
  },
  {
    id: "blowpass", name: "Blowpass", source: "Blowpass/Blowpass.py", site: "blowpass",
    caps: { media: MEDIA_ALL, gallery: GAL_ALL, performer: PERF_ALL },
    retired: ["blowbanged", "blowpasspartners", "sunlustxxx"],
    helpers: String.raw`
const STUDIO_RENAME = {
  "1000facials": "1000 Facials", immorallive: "Immoral Live", MommyBlowsBest: "Mommy Blows Best",
  onlyteenblowjobs: "Only Teen Blowjobs", Sunlustxxx: "Sun Lust XXX",
};
const NETWORK_STUDIOS = new Set([
  ...Object.values(STUDIO_RENAME), "Blowbanged", "Blowpass", "Squirting Orgies", "Throated",
]);
function determineStudio(raw) {
  if (raw.serie_name === "Squirting Orgies") return "Squirting Orgies";
  const name = STUDIO_RENAME[raw.studio_name];
  return name === undefined ? null : name;
}
function withNetwork(studio, name) {
  let out = name ? { ...studio, name } : { ...studio };
  if (NETWORK_STUDIOS.has(out.name)) out = { ...out, parent: { name: "Blowpass (Network)" } };
  return out;
}
function blowpass(obj, raw) {
  const partner = altwolia.partner_studio(raw);
  if (partner) return replace_all(obj, "studio", () => partner);
  const override = determineStudio(raw);
  return replace_all(obj, "studio", s => withNetwork(s, override));
}
function blowpassScene(obj, raw) {
  return retiredOwnUrl(blowpass(obj, raw), raw);
}`,
    scene: "blowpassScene", gallery: "blowpass", performer: null,
  },
  {
    id: "bskow", name: "BSkow", source: "BSkow/BSkow.py", site: "bskow",
    caps: { media: MEDIA_ALL, gallery: GAL_ALL, performer: PERF_ALL }, retired: [],
    helpers: String.raw`
function bskow(obj, raw) {
  return altwolia.append_scene_number(obj, raw);
}`,
    scene: "bskow", gallery: null, performer: null,
  },
  {
    id: "burningangel", name: "Burning Angel", source: "BurningAngel/BurningAngel.yml", site: "burningangel",
    caps: { media: MEDIA_ALL, gallery: GAL_ALL, performer: PERF_ALL }, retired: [],
  },
  {
    id: "chaosmen", name: "ChaosMen", source: "ChaosMen/ChaosMen.py", site: "chaosmen",
    caps: { media: MEDIA_ALL, gallery: null, performer: PERF_ALL }, retired: ["chaosmenpartners"],
    helpers: String.raw`
function chaosmen(obj, raw) {
  const partner = altwolia.partner_studio(raw);
  if (partner) obj = replace_all(obj, "studio", () => partner);
  return retiredOwnUrl(obj, raw);
}`,
    scene: "chaosmen", gallery: null, performer: null,
  },
  {
    id: "disruptivefilms", name: "Disruptive Films", source: "disruptivefilms/disruptivefilms.yml", site: "disruptivefilms",
    caps: { media: MEDIA_ALL, gallery: GAL_ALL, performer: PERF_ALL }, retired: [],
  },
  {
    id: "dogfartnetwork", name: "Dogfart Network", source: "DogfartNetwork/DogfartNetwork.py", site: "dogfartnetwork",
    caps: { media: MEDIA_ALL, gallery: GAL_ALL, performer: PERF_ALL }, retired: ["dfxtrapartners"],
    helpers: String.raw`
const SITENAME_PRETTY_MAP = { Dfxtra: "DFXtra", DownlowBoys: "Downlow Boys" };
const PARTNERS = new Set(["Dfxtrapartners"]);
function dogfartnetwork(obj, raw) {
  const partner = altwolia.partner_studio(raw);
  if (partner) return replace_all(obj, "studio", () => partner);
  const pretty = raw.sitename_pretty;
  if (!pretty) return obj;
  const name = SITENAME_PRETTY_MAP[pretty] || pretty;
  const studio = { name };
  if (!PARTNERS.has(name)) studio.parent = { name: "Dogfart Network" };
  return replace_all(obj, "studio", s => ({ ...s, ...studio }));
}
function dogfartnetworkScene(obj, raw) {
  return retiredOwnUrl(dogfartnetwork(obj, raw), raw);
}`,
    scene: "dogfartnetworkScene", gallery: "dogfartnetwork", performer: null,
  },
  {
    id: "evilangel", name: "Evil Angel", source: "EvilAngel/EvilAngel.py", site: "evilangel",
    caps: { media: MEDIA_ALL, gallery: GAL_ALL, performer: PERF_ALL }, retired: [],
    helpers: String.raw`
const CHANNEL_NAME_MAP = {
  AnalPlaytime: "Anal Acrobats", "Anal Trixxx": "AnalTriXXX", Belladonna: "Belladonna Entertainment",
  "Christoph Clark": "Christoph Clark Online", "Jonni Darkko ": "Jonni Darkko XXX",
  LatexPlaytime: "Latex Playtime", "Le Wood": "LeWood", "Secret Crush ": "Secret Crush",
};
const SERIE_NAME_MAP = { TransPlaytime: "TS Playground", XXXmailed: "Blackmailed", "Anal.Oil.Latex.": "Latex Playtime" };
const SITE_MAP = {
  iloveblackshemales: "I Love Black Shemales", johnleslie: "John Leslie", lexingtonsteele: "Lexington Steele",
  nachovidalhardcore: "Nacho Vidal Hardcore", pansexualx: "PansexualX", pantypops: "Panty Pops",
  povblowjobs: "POV Blowjobs", roccosiffredi: "Rocco Siffredi", shemaleidol: "Shemale Idol",
  sheplayswithhercock: "She Plays With Her Cock", strapattackers: "Strap Attackers",
  tittycreampies: "Titty Creampies", transgressivexxx: "TransgressiveXXX", tsfactor: "TS Factor",
};
const SERIE_EXTRA = [...Object.keys(SERIE_NAME_MAP), "PansexualX", "Panty Pops"];
const CHANNEL_EXTRA = [...Object.keys(CHANNEL_NAME_MAP), "Aiden Riley", "Buttman", "Christoph's Big Natural Tits", "Cock Choking Sluts", "Euro Angels", "Gaping Angels", "Jake Malone", "Kevin Moore", "Transsexual Angel", "TransgressiveXXX"];
const NOT_EVIL_ANGEL_CHILDREN = new Set(["Evil Angel", "LeWood"]);
function siteLabel(url) {
  const m = /^https?:\/\/([^/?#]+)/i.exec(String(url || ""));
  if (!m) return "";
  const host = m[1].replace(/^[^@]*@/, "").replace(/:\d+$/, "").toLowerCase();
  const parts = host.split(".");
  return parts.length > 1 ? parts[parts.length - 2] : host;
}
function determineStudio(raw) {
  const available = raw.availableOnSite || [];
  const main = dig(raw, "mainChannel", "name");
  const serie = raw.serie_name;
  if (serie === "She-Male Idol") return "Shemale Idol";
  const siteMatch = available.find(s => Object.prototype.hasOwnProperty.call(SITE_MAP, s));
  if (siteMatch !== undefined) return Object.prototype.hasOwnProperty.call(SITE_MAP, siteMatch) ? SITE_MAP[siteMatch] : siteMatch;
  if (SERIE_EXTRA.includes(serie)) return Object.prototype.hasOwnProperty.call(SERIE_NAME_MAP, serie) ? SERIE_NAME_MAP[serie] : serie;
  if (CHANNEL_EXTRA.includes(main)) return Object.prototype.hasOwnProperty.call(CHANNEL_NAME_MAP, main) ? CHANNEL_NAME_MAP[main] : main;
  const names = (raw.channels || []).map(c => c && c.name);
  const directorMatch = ["Joey Silvera", "Mike Adriano"].find(n => names.includes(n));
  if (directorMatch) return directorMatch;
  const desc = raw.movie_desc || raw.description;
  if (desc && String(desc).indexOf("BAM Visions") !== -1) return "BAM Visions";
  return null;
}
function fixTs(text) {
  const s = String(text);
  let out = "";
  for (let i = 0; i < s.length; i++) {
    if (s[i] === "T" && i > 0 && /[a-z]/.test(s[i - 1]) && s.slice(i, i + 5) === "Trans") { out += "ts"; i += 4; }
    else out += s[i];
  }
  return out;
}
function hasWorkingUrl(url) { return ["lewood", "lexingtonsteele"].indexOf(siteLabel(url)) === -1; }
function withNetwork(studio, name) {
  let out = name ? { ...studio, name } : { ...studio };
  if (!NOT_EVIL_ANGEL_CHILDREN.has(out.name)) out = { ...out, parent: { name: "Evil Angel" } };
  return out;
}
function evilangel(obj, raw) {
  const override = determineStudio(raw);
  obj = replace_all(obj, "studio", s => withNetwork(s, override));
  obj = replace_at(obj, ["details"], fixTs);
  obj = replace_at(obj, ["synopsis"], fixTs);
  if (obj.urls && obj.urls.length) obj = { ...obj, urls: obj.urls.filter(hasWorkingUrl) };
  return obj;
}`,
    scene: "evilangel", gallery: "evilangel", performer: null,
  },
  {
    id: "falconstudios", name: "Falcon Studios", source: "FalconStudios/FalconStudios.py", site: "falconstudios",
    caps: { media: MEDIA_ALL, gallery: null, performer: PERF_ALL }, retired: ["falconstudiospartners"],
    helpers: String.raw`
const STUDIO_MAP = { "Hot House": "Hot House Entertainment", "Naked Sword Originals": "NakedSword" };
function renameStudios(obj) {
  return replace_all(obj, "studio", s => ({ ...s, name: STUDIO_MAP[s.name] || s.name }));
}
function falconstudios(obj, raw) {
  return retiredOwnUrl(renameStudios(altwolia.append_scene_number(obj, raw)), raw);
}`,
    scene: "falconstudios", gallery: null, performer: null,
  },
  {
    id: "filthykings", name: "Filthy Kings", source: "filthykings/filthykings.py", site: "filthykings",
    caps: { media: MEDIA_ALL, gallery: GAL_ALL, performer: PERF_ALL }, retired: [],
    helpers: String.raw`
function studioFromSerie(raw) {
  const parent = raw.sitename_pretty || "Filthy Kings";
  const serie = raw.serie_name;
  if (serie && serie !== parent) return { name: serie, parent: { name: parent } };
  return { name: parent };
}
function filthykings(obj, raw) {
  return replace_all(obj, "studio", () => studioFromSerie(raw));
}`,
    scene: "filthykings", gallery: "filthykings", performer: null,
  },
  {
    id: "fistinginferno", name: "Fisting Inferno", source: "FistingInferno/FistingInferno.py", site: "fistinginferno",
    caps: { media: MEDIA_ALL, gallery: GAL_ALL, performer: PERF_ALL },
    retired: ["clubinfernodungeon", "fistingcentral"],
    helpers: String.raw`
const FALLBACK_STUDIO = "Fisting Inferno";
function fistinginferno(obj, raw) {
  const name = dig(raw, "mainChannel", "name") || dig(raw, "channels", 0, "name");
  if (name) return replace_all(obj, "studio", s => ({ ...s, name, parent: { name: FALLBACK_STUDIO } }));
  return replace_all(obj, "studio", s => ({ ...s, name: FALLBACK_STUDIO }));
}
function fistinginfernoScene(obj, raw) {
  return retiredOwnUrl(altwolia.append_scene_number(fistinginferno(obj, raw), raw), raw);
}
async function fistinginfernoGallery(obj, raw, ctx) {
  if ((!raw.channels || !raw.channels.length) && raw.clip_id) {
    const api = await altwolia.api_scene_from_id(ctx, SITE, String(raw.clip_id), CONFIG);
    if (api) raw = api;
  }
  return fistinginferno(obj, raw);
}`,
    scene: "fistinginfernoScene", gallery: "fistinginfernoGallery", performer: null,
  },
  {
    id: "gangbangcreampie", name: "Gangbang Creampie", source: "GangBangCreampie/GangBangCreampie.py", site: "gangbangcreampie",
    caps: { media: MEDIA_ALL, gallery: GAL_URL, performer: null }, retired: [],
    helpers: String.raw`
function gangbangcreampie(obj) {
  return replace_all(obj, "studio", s => ({ ...s, name: "Gangbang Creampie" }));
}`,
    scene: "gangbangcreampie", gallery: "gangbangcreampie", performer: null,
  },
  {
    id: "genderxfilms", name: "GenderXFilms", source: "GenderXFilms/GenderXFilms.py", site: "genderxfilms",
    caps: { media: MEDIA_ALL, gallery: GAL_ALL, performer: PERF_ALL }, retired: ["genderxpartners"],
    helpers: String.raw`
function genderxfilms(obj, raw) {
  const studio = altwolia.partner_studio(raw) || { name: "GenderXFilms" };
  return replace_all(obj, "studio", s => ({ ...s, ...studio }));
}
function genderxfilmsScene(obj, raw) {
  return retiredOwnUrl(genderxfilms(obj, raw), raw);
}`,
    scene: "genderxfilmsScene", gallery: "genderxfilms", performer: null,
  },
  {
    id: "girlfriendsfilms", name: "Girlfriends Films", source: "Girlfriendsfilms/Girlfriendsfilms.py", site: "girlfriendsfilms",
    caps: { media: MEDIA_ALL, gallery: GAL_URL, performer: PERF_ALL }, retired: ["girlfriendsfilmspartners"],
    helpers: String.raw`
function girlfriendsfilms(obj, raw) {
  const studio = altwolia.partner_studio(raw) || { name: "Girlfriends Films" };
  return replace_all(obj, "studio", s => ({ ...s, ...studio }));
}
function girlfriendsfilmsScene(obj, raw) {
  return retiredOwnUrl(altwolia.append_scene_number(girlfriendsfilms(obj, raw), raw, " - "), raw);
}`,
    scene: "girlfriendsfilmsScene", gallery: "girlfriendsfilms", performer: null,
  },
  {
    id: "gloryholesecrets", name: "Gloryhole Secrets", source: "Gloryholesecrets/Gloryholesecrets.py", site: "gloryholesecrets",
    caps: { media: MEDIA_ALL, gallery: GAL_ALL, performer: PERF_ALL }, retired: ["gloryholesecretspartners"],
    helpers: String.raw`
function gloryholesecrets(obj, raw) {
  const studio = altwolia.partner_studio(raw) || { name: "Gloryhole Secrets" };
  return replace_all(obj, "studio", s => ({ ...s, ...studio }));
}
function gloryholesecretsScene(obj, raw) {
  return retiredOwnUrl(gloryholesecrets(obj, raw), raw);
}`,
    scene: "gloryholesecretsScene", gallery: "gloryholesecrets", performer: null,
  },
  {
    id: "hothouse", name: "Hot House", source: "HotHouse/HotHouse.py", site: "hothouse",
    caps: { media: MEDIA_ALL, gallery: null, performer: PERF_ALL }, retired: [],
    helpers: String.raw`
const STUDIO_MAP = { "Hot House": "Hot House Entertainment", "Naked Sword Originals": "NakedSword" };
function renameStudios(obj) {
  return replace_all(obj, "studio", s => ({ ...s, name: STUDIO_MAP[s.name] || s.name }));
}
function hothouse(obj, raw) {
  return renameStudios(altwolia.append_scene_number(obj, raw));
}`,
    scene: "hothouse", gallery: null, performer: null,
  },
  {
    id: "interracialvision", name: "InterracialVision", source: "InterracialVision/Interracialvision.yml", site: "interracialvision",
    caps: { media: MEDIA_ALL, gallery: GAL_URL, performer: PERF_ALL }, retired: [],
  },
  {
    id: "lethalhardcore", name: "LethalHardcore", source: "LethalHardcore/LethalHardcore.yml", site: "lethalhardcore",
    caps: { media: MEDIA_ALL, gallery: GAL_URL, performer: PERF_ALL }, retired: [],
  },
  {
    id: "lfactor", name: "Lesbian Factor", source: "LFactor/LFactor.py", site: "lesbianfactor",
    caps: { media: MEDIA_ALL, gallery: GAL_ALL, performer: PERF_ALL }, retired: [],
    helpers: String.raw`
const STUDIO = { name: "Lesbian Factor", parent: { name: "Devil's Film (Network)" } };
function lfactor(obj, raw) {
  if (raw.sitename !== "lesbianfactor") return obj;
  return replace_all(obj, "studio", () => STUDIO);
}`,
    scene: "lfactor", gallery: "lfactor", performer: null,
  },
  {
    id: "maskurbate", name: "Maskurbate", source: "Maskurbate/Maskurbate.yml", site: "maskurbate",
    caps: { media: MEDIA_ALL, gallery: GAL_ALL, performer: PERF_ALL }, retired: [],
  },
  {
    id: "nextdoorstudios", name: "Next Door Studios", source: "NextDoorStudios/NextDoorStudios.py", site: "nextdoorstudios",
    caps: { media: MEDIA_ALL, gallery: GAL_ALL, performer: PERF_ALL }, retired: ["nextdoororiginals", "tommydxxx"],
    helpers: String.raw`
const SITE_MAP = { samuelotoole: "Samuel O'Toole", tommydxxx: "Tommy D XXX" };
function determineStudio(raw) {
  const available = raw.availableOnSite || [];
  if (raw.studio_name === "Next Door Studios") {
    const movieTitle = raw.movie_title;
    if (typeof movieTitle === "string" && movieTitle.indexOf("NDE - ") === 0) return "Next Door Ebony";
  }
  const siteMatch = available.find(s => Object.prototype.hasOwnProperty.call(SITE_MAP, s));
  return siteMatch === undefined ? null : SITE_MAP[siteMatch];
}
function nextdoorstudios(obj, raw) {
  const override = determineStudio(raw);
  if (override) return replace_all(obj, "studio", s => ({ ...s, name: override }));
  return obj;
}
function nextdoorstudiosScene(obj, raw) {
  return retiredOwnUrl(nextdoorstudios(obj, raw), raw);
}
function nextdoorstudiosPerformer(obj, raw) {
  const url = altwolia.hub_performer_url(raw, SITE, "asgmax");
  if (url) obj.urls = [url];
  return obj;
}`,
    scene: "nextdoorstudiosScene", gallery: "nextdoorstudios", performer: "nextdoorstudiosPerformer",
  },
  {
    id: "openlife", name: "OpenLife", source: "OpenLife/OpenLife.py", site: "openlife",
    caps: { media: MEDIA_ALL, gallery: GAL_ALL, performer: PERF_ALL },
    retired: ["ashleyfires", "devonlee", "dylanryder", "lanesisters", "tealconrad"],
    helpers: String.raw`
function openlife(obj, raw) {
  return retiredOwnUrl(obj, raw);
}`,
    scene: "openlife", gallery: null, performer: null,
  },
  {
    id: "playboytv", name: "PlayboyTV", source: "PlayboyTV/PlayboyTV.py", site: "playboytv",
    caps: { media: ["url"], gallery: null, performer: null }, retired: [],
    helpers: String.raw`
function buildTitle(raw) {
  const serie = String(raw.serie_name || "").trim();
  const movie = String(raw.movie_title || "").trim();
  const episode = String(raw.title || "").trim();
  if (serie && movie && episode) return serie + " - " + movie + ", " + episode;
  if (serie && episode) return serie + " - " + episode;
  return episode || serie || null;
}
function playboytv(obj, raw) {
  const title = buildTitle(raw);
  if (title) obj.title = title;
  const urlTitle = raw.url_title || "";
  const clipId = raw.clip_id || "";
  obj.urls = [
    "https://www.playboytv.com/en/episode/playboytv/" + urlTitle + "/" + clipId,
    "https://members.playboytv.com/en/episode/playboytv/" + urlTitle + "/" + clipId,
  ];
  delete obj.groups;
  const nsfw = dig(raw, "multicontent_data", "nsfw");
  if (Array.isArray(nsfw)) {
    const hero = nsfw.find(e => e && e.name === "contentHero");
    const thumb = nsfw.find(e => e && e.name === "thumbnail");
    const file = (hero && hero.file) || (thumb && thumb.file);
    if (file) obj.image = "https://transform.gammacdn.com/media/" + file;
  }
  return obj;
}`,
    scene: "playboytv", gallery: null, performer: null,
  },
  {
    id: "pridestudios", name: "Pride Studios", source: "PrideStudios/PrideStudios.py", site: "pridestudios",
    caps: { media: MEDIA_ALL, gallery: GAL_ALL, performer: PERF_ALL }, retired: [],
    helpers: String.raw`
const FALLBACK_STUDIO = "Pride Studios";
function channelName(raw) {
  if (raw.sitename === "pridestudios") return null;
  const main = dig(raw, "mainChannel", "name");
  if (main) return main;
  const first = dig(raw, "channels", 0, "name");
  return first || null;
}
function pridestudios(obj, raw) {
  const name = channelName(raw) || FALLBACK_STUDIO;
  if (name === FALLBACK_STUDIO) return replace_all(obj, "studio", s => ({ ...s, name: FALLBACK_STUDIO }));
  return replace_all(obj, "studio", s => ({ ...s, name, parent: { name: FALLBACK_STUDIO } }));
}
function pridestudiosScene(obj, raw) {
  obj = pridestudios(obj, raw);
  if (!obj.urls || !obj.urls.length) {
    const url = altwolia.own_site_url(raw, SITE);
    if (url) obj.urls = [url];
  }
  return obj;
}
function pridestudiosPerformer(obj, raw) {
  const url = altwolia.hub_performer_url(raw, SITE, "asgmax");
  if (url) obj.urls = [url];
  return obj;
}`,
    scene: "pridestudiosScene", gallery: "pridestudios", performer: "pridestudiosPerformer",
  },
  {
    id: "ragingstallion", name: "Raging Stallion", source: "RagingStallion/RagingStallion.py", site: "ragingstallion",
    caps: { media: MEDIA_ALL, gallery: GAL_ALL, performer: PERF_ALL }, retired: ["ragingstallionpartners"],
    helpers: String.raw`
const STUDIO_MAP = { "Hot House": "Hot House Entertainment", "Naked Sword Originals": "NakedSword" };
function renameStudio(studio) {
  if (typeof studio.name === "string") return { ...studio, name: STUDIO_MAP[studio.name] || studio.name };
  return studio;
}
function renameStudios(obj) { return replace_all(obj, "studio", renameStudio); }
function ragingstallion(obj, raw) {
  return retiredOwnUrl(renameStudios(altwolia.append_scene_number(obj, raw)), raw);
}
function ragingstallionGallery(obj) { return renameStudios(obj); }`,
    scene: "ragingstallion", gallery: "ragingstallionGallery", performer: null,
  },
  {
    id: "roccosiffredi", name: "Rocco Siffredi", source: "RoccoSiffredi/RoccoSiffredi.py", site: "roccosiffredi",
    caps: { media: MEDIA_ALL, gallery: GAL_ALL, performer: PERF_ALL }, retired: ["roccosiffredipartners"],
    helpers: String.raw`
function roccosiffredi(obj, raw) {
  const partner = altwolia.partner_studio(raw);
  if (partner) obj = replace_all(obj, "studio", () => partner);
  return replace_all(obj, "urls", url => String(url).replace("/en/movie/", "/en/dvd/"));
}
function roccosiffrediScene(obj, raw) {
  return retiredOwnUrl(altwolia.append_scene_number(roccosiffredi(obj, raw), raw, " - "), raw);
}`,
    scene: "roccosiffrediScene", gallery: "roccosiffredi", performer: "roccosiffredi",
  },
  {
    id: "tabooheat", name: "TabooHeat", source: "TabooHeat/TabooHeat.yml", site: "tabooheat",
    caps: { media: MEDIA_ALL, gallery: GAL_ALL, performer: PERF_ALL }, retired: [],
  },
  {
    id: "virtualrealporn", name: "VirtualRealPorn (Network)", source: "VirtualRealPorn/VirtualRealPorn.py", site: "virtualrealporn",
    vrp: true,
    caps: { media: MEDIA_ALL, gallery: GAL_ALL, performer: PERF_ALL }, retired: [],
  },
  {
    id: "wicked", name: "Wicked", source: "Wicked/Wicked.py", site: "wicked",
    caps: { media: MEDIA_ALL, gallery: GAL_ALL, performer: PERF_ALL }, retired: [],
    helpers: String.raw`
const PARTNER_STUDIOS = {
  wkaddicted2girls: "Addicted 2 Girls", wkadulttime: "Adult Time", wkeroticax: "EroticaX",
  wkhardx: "HardX", wkzerotolerancefilms: "Zero Tolerance Films",
};
function wickedPartner(obj, raw) {
  const partner = (raw.channels || []).find(c => c && c.type === "Partner Channel");
  if (partner) obj.studio = { name: PARTNER_STUDIOS[partner.id] || String(partner.name || "").trim() };
  return obj;
}
function wicked(obj, raw) {
  obj = wickedPartner(obj, raw);
  if ((!obj.urls || !obj.urls.length) && raw.sitename && raw.url_title && raw.clip_id) {
    obj.urls = [altwolia.build_scene_url(SITE, raw.sitename, raw.url_title, raw.clip_id)];
  }
  return altwolia.append_scene_number(obj, raw, " - ");
}`,
    scene: "wicked", gallery: "wickedPartner", performer: null,
  },
  {
    id: "xempire", name: "XEmpire", source: "xEmpire/xEmpire.py", site: "xempire",
    caps: { media: MEDIA_ALL, gallery: GAL_ALL, performer: PERF_ALL }, retired: [],
    helpers: String.raw`
const NETWORK_STUDIOS = new Set(["AllBlackX", "DarkX", "EroticaX", "HardX", "LesbianX"]);
function xempireStudio(studio) {
  let out = { ...studio };
  if (out.name === "Xempire") out.name = "XEmpire";
  if (NETWORK_STUDIOS.has(out.name)) out.parent = { name: "XEmpire" };
  return out;
}
function xempire(obj) { return replace_all(obj, "studio", xempireStudio); }`,
    scene: "xempire", gallery: "xempire", performer: "xempire",
  },
  {
    id: "zerotolerancefilms", name: "Zero Tolerance Films", source: "zerotolerancefilms/zerotolerancefilms.py", site: "zerotolerancefilms",
    caps: { media: MEDIA_ALL, gallery: GAL_ALL, performer: PERF_ALL }, retired: [],
    helpers: String.raw`
const CHANNEL_STUDIOS = {
  "3rddegree": "3rd Degree", addicted2girls: "Addicted 2 Girls", diabolic: "Diabolic",
  thirddegreefilms: "3rd Degree", ztfadulttime: "Adult Time", ztfhardx: "HardX", ztfilms: "Zero Tolerance Films",
};
const SITE_STUDIOS = {
  "3rddegreefilms": "3rd Degree", addicted2girls: "Addicted 2 Girls", diabolic: "Diabolic",
  zerotolerancefilms: "Zero Tolerance Films",
};
const NETWORK_STUDIOS = new Set(["3rd Degree", "Addicted 2 Girls", "Diabolic"]);
function studioName(raw) {
  const channel = (raw.channels || [])[0] || {};
  const fromChannel = CHANNEL_STUDIOS[channel.id];
  if (fromChannel) return fromChannel;
  if (channel.type === "Partner Channel") return channel.name;
  return SITE_STUDIOS[raw.sitename] === undefined ? null : SITE_STUDIOS[raw.sitename];
}
function zerotolerancefilms(obj, raw) {
  const name = studioName(raw);
  if (!name) return obj;
  const studio = { name };
  if (NETWORK_STUDIOS.has(name)) studio.parent = { name: "Zero Tolerance Films" };
  return replace_all(obj, "studio", () => studio);
}
function zerotolerancefilmsScene(obj, raw) {
  obj = zerotolerancefilms(obj, raw);
  if ((!obj.urls || !obj.urls.length) && raw.sitename && raw.url_title && raw.clip_id) {
    obj.urls = [altwolia.build_scene_url(SITE, raw.sitename, raw.url_title, raw.clip_id)];
  }
  return obj;
}`,
    scene: "zerotolerancefilmsScene", gallery: "zerotolerancefilms", performer: null,
  },
];

const VRP_HOSTS = ["virtualrealgay", "virtualrealjapan", "virtualrealpassion", "virtualrealporn", "virtualrealtrans"];

function domains(site) {
  const set = new Set();
  if (site.vrp) {
    for (const host of VRP_HOSTS) { set.add(host + ".com"); set.add("www." + host + ".com"); }
  } else {
    set.add("www." + site.site + ".com");
    set.add(site.site + ".com");
  }
  set.add("*.algolia.net");
  return [...set].sort();
}

function sha(site) {
  try {
    return createHash("sha256").update(readFileSync(join(upstream, site.source))).digest("hex");
  } catch {
    return "";
  }
}

function capabilities(caps) {
  const parts = [];
  parts.push("media: " + JSON.stringify(caps.media).replace(/,/g, ", "));
  if (caps.gallery && caps.gallery.length) parts.push("gallery: " + JSON.stringify(caps.gallery).replace(/,/g, ", "));
  if (caps.performer && caps.performer.length) parts.push("performer: " + JSON.stringify(caps.performer).replace(/,/g, ", "));
  return parts.join(", ");
}

function render(site) {
  const digest = sha(site);
  const lines = [];
  const upstreamPath = site.source.split("/");
  lines.push("// SPDX-License-Identifier: AGPL-3.0-only");
  lines.push(`// Adapted from stashapp/CommunityScrapers scrapers/${upstreamPath.join("/")}.`);
  lines.push(`// Upstream commit: ${COMMIT}.${digest ? " Upstream sha256: " + digest + "." : ""}`);
  lines.push("// Generated by tools/stash_altwolia.mjs; manual edits are not preserved.");
  lines.push("// Modified: native QuickJS port of the shared Altwolia Algolia client with TMDB-style output.");
  lines.push("// Note: group (movie/serie) scraping is not ported; this service has no group resource.");
  lines.push(site.vrp ? 'import { vrp } from "@media/core";' : 'import { altwolia, dig, replace_all, replace_at } from "@media/core";');
  lines.push("");
  lines.push("export const manifest = {");
  lines.push(`  id: ${JSON.stringify("stash_" + site.id)}, name: ${JSON.stringify(site.name)}, version: "1.0.0",`);
  lines.push(`  category: "adult", domains: ${JSON.stringify(domains(site))}, default_enabled: false,`);
  lines.push(`  capabilities: { ${capabilities(site.caps)} },`);
  lines.push("};");
  lines.push("");

  if (site.vrp) {
    lines.push("export async function search(ctx) { return vrp.scene_search(ctx); }");
    lines.push("export async function fragment(ctx) { return vrp.scene_fragment(ctx); }");
    lines.push("export async function url(ctx) { return vrp.scene_url(ctx); }");
    lines.push("export async function gallery_url(ctx) { return vrp.gallery_url(ctx); }");
    lines.push("export async function gallery_fragment(ctx) { return vrp.gallery_fragment(ctx); }");
    lines.push("export async function performer_search(ctx) { return vrp.performer_search(ctx); }");
    lines.push("export async function performer_fragment(ctx) { return vrp.performer_fragment(ctx); }");
    lines.push("export async function performer_url(ctx) { return vrp.performer_url(ctx); }");
    lines.push("");
    return lines.join("\n");
  }

  lines.push(`const SITE = ${JSON.stringify(site.site)};`);
  lines.push(`const RETIRED = ${JSON.stringify(site.retired)};`);
  lines.push("function retiredOwnUrl(obj, raw) {");
  lines.push("  if ((!obj.urls || !obj.urls.length) && RETIRED.includes(raw.sitename)) {");
  lines.push("    const url = altwolia.own_site_url(raw, SITE);");
  lines.push("    if (url) obj.urls = [url];");
  lines.push("  }");
  lines.push("  return obj;");
  lines.push("}");
  if (site.helpers) { lines.push(site.helpers); }
  lines.push("");

  const config = ["const CONFIG = {", `  site: SITE,`, `  retired: RETIRED,`];
  if (site.scene) config.push(`  scene: ${site.scene},`);
  if (site.gallery) config.push(`  gallery: ${site.gallery},`);
  if (site.performer) config.push(`  performer: ${site.performer},`);
  config.push("};");
  lines.push(config.join("\n"));
  lines.push("");

  const media = site.caps.media;
  if (media.includes("search")) lines.push("export async function search(ctx) { return altwolia.scene_search(ctx, CONFIG); }");
  if (media.includes("fragment")) lines.push("export async function fragment(ctx) { return altwolia.scene_fragment(ctx, CONFIG); }");
  if (media.includes("url")) lines.push("export async function url(ctx) { return altwolia.scene_url(ctx, CONFIG); }");
  const gallery = site.caps.gallery || [];
  if (gallery.includes("url")) lines.push("export async function gallery_url(ctx) { return altwolia.gallery_url(ctx, CONFIG); }");
  if (gallery.includes("fragment")) lines.push("export async function gallery_fragment(ctx) { return altwolia.gallery_fragment(ctx, CONFIG); }");
  const performer = site.caps.performer || [];
  if (performer.includes("search")) lines.push("export async function performer_search(ctx) { return altwolia.performer_search(ctx, CONFIG); }");
  if (performer.includes("fragment")) lines.push("export async function performer_fragment(ctx) { return altwolia.performer_fragment(ctx, CONFIG); }");
  if (performer.includes("url")) lines.push("export async function performer_url(ctx) { return altwolia.performer_url(ctx, CONFIG); }");
  lines.push("");
  return lines.join("\n");
}

for (const site of SITES) {
  const target = join(root, "scripts", "stash_" + site.id + ".js");
  writeFileSync(target, render(site));
  process.stdout.write(`generated stash_${site.id}.js (${domains(site).length} domains)\n`);
}
console.log(`wrote ${SITES.length} scripts`);
