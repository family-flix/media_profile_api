#!/usr/bin/env node
// Emits native QuickJS scripts for the 35 project1service.com ("Aylo") network
// scrapers that upstream ships as thin Python wrappers over `scrapers/AyloAPI`.
// Run with: node tools/stash_aylo.mjs
//
// The shared REST client itself lives in `src/runtime/core.js` (exported as
// `aylo`); each generated file only carries the per-site search domains and the
// upstream postprocess/filter/redirect functions.
import { createHash } from "node:crypto";
import { readFileSync, writeFileSync } from "node:fs";
import { dirname, join } from "node:path";
import { fileURLToPath } from "node:url";

const root = join(dirname(fileURLToPath(import.meta.url)), "..");
const upstream = process.env.UPSTREAM || "/tmp/cs/scrapers";
const COMMIT = "1564334cf827c97e9d5c0a247823b6eedac444ca";

const mapConst = (name, value) => `const ${name} = ${JSON.stringify(value)};`;
const renameHelper = map =>
  `${mapConst("STUDIO_MAP", map)}\n` +
  "function renameStudio(studio) {\n" +
  "  const renamed = { ...studio, name: STUDIO_MAP[studio.name] || studio.name };\n" +
  "  if (studio.parent) renamed.parent = renameStudio(studio.parent);\n" +
  "  return renamed;\n" +
  "}";

const SITES = [
  {
    id: "stash_babes", name: "Babes", source: "Babes/Babes.yml",
    hosts: ["babes.com"], search: ["babes"],
    gallery: ["url"], performer: true,
  },
  {
    id: "stash_bangbros", name: "BangBros", source: "BangBros/BangBros.py",
    hosts: ["bangbros.com", "sexselector.com", "virtualporn.com"],
    search: ["bangbros", "sexselector", "virtualporn"],
    gallery: ["url", "fragment"], performer: true, performerIsScene: true,
    helpers: [
      mapConst("STUDIO_MAP", { AvaSpice: "Ava Spice", "Can He Score": "Can He Score?", MomIsHorny: "Mom Is Horny", "Dad's Love Porn": "Dads Love Porn" }),
      mapConst("STUDIO_DOMAINS", { "Sex Selector": "www.sexselector.com", "Virtual Porn": "virtualporn.com" }),
    ].join("\n"),
    sceneFn: String.raw`function scene(obj) {
  const domain = STUDIO_DOMAINS[dig(obj, "studio", "name")] || "bangbros.com";
  const fix = url => domain === "www.sexselector.com" ? url.replace("www.bangbros.com", domain) : url.replace("/scene/", "/video/").replace("www.bangbros.com", domain);
  const fixed = replace_all(obj, "urls", fix);
  return replace_at(fixed, ["studio", "name"], name => STUDIO_MAP[name] || name);
}`,
  },
  {
    id: "stash_blackmaleme", name: "BlackMaleMe", source: "BlackMaleMe/BlackMaleMe.py",
    hosts: ["blackmaleme.com"], search: ["blackmaleme"],
    gallery: [], performer: false,
    sceneFn: String.raw`function scene(obj) {
  const fixed = replace_at(obj, ["studio"], () => ({ name: "Black Male Me" }));
  return replace_all(fixed, "urls", url => url.replace("www.bromo.com", "www.blackmaleme.com"));
}`,
  },
  {
    id: "stash_brazzers", name: "Brazzers", source: "Brazzers/Brazzers.py",
    hosts: ["brazzers.com", "brazzersvr.com", "brazzersnetwork.com"],
    search: ["brazzersnetwork", "brazzersvr"],
    gallery: ["url", "fragment"], performer: true, performerIsScene: true,
    helpers: mapConst("STUDIO_MAP", { JugFuckers: "Jug Fuckers", "Shes Gonna Squirt": "She's Gonna Squirt", zzvr: "Brazzers VR" }),
    sceneFn: String.raw`function scene(obj, raw) {
  const domain = dig(raw, "isVR") ? "brazzersvr.com" : "brazzers.com";
  let fixed = replace_all(obj, "urls", url => url.replace("/scene/", "/video/").replace("/model/", "/pornstar/").replace("brazzers.com", domain));
  fixed = replace_at(fixed, ["studio", "name"], name => STUDIO_MAP[name] || name);
  const tags = dig(obj, "tags") || [];
  if (tags.some(tag => tag.name === "Brazzers Live")) fixed = replace_at(fixed, ["studio", "name"], () => "Brazzers Live");
  return fixed;
}`,
  },
  {
    id: "stash_bromo", name: "Bromo", source: "Bromo/Bromo.py",
    hosts: ["bromo.com"], search: ["bromo"],
    gallery: ["url", "fragment"], performer: true,
    sceneFn: String.raw`function scene(obj) {
  const fixed = replace_all(obj, "studio", studio => ({ name: studio.name === "Bromo BlackMaleMe" ? "Bromo" : studio.name, parent: { name: "Men.com (Network)" } }));
  return replace_all(fixed, "urls", url => url.replace("men.com/scene/", "men.com/sceneid/"));
}`,
  },
  {
    id: "stash_czechhunter", name: "Czech Hunter (BigStr)", source: "CzechHunter/CzechHunter.py",
    hosts: ["czechhunter.com", "debtdandy.com", "dirtyscout.com"],
    search: ["czechhunter", "debtdandy", "dirtyscout"],
    gallery: ["url", "fragment"], performer: true, performerIsScene: true,
    sceneFn: String.raw`function scene(obj) {
  const name = dig(obj, "studio", "name");
  const replacement = name === "Czech Hunter" ? "czechhunter.com" : name === "Debt Dandy" ? "debtdandy.com" : name === "Dirty Scout" ? "dirtyscout.com" : "bigstr.com";
  return replace_all(obj, "urls", url => url.replace("bigstr.com", replacement));
}`,
  },
  {
    id: "stash_deviante", name: "Deviante", source: "Deviante/Deviante.py",
    hosts: ["deviante.com", "eroticspice.com", "forgivemefather.com", "loveherass.com", "prettydirtyteens.com", "sexworking.com"],
    search: ["eroticspice", "forgivemefather", "loveherass", "prettydirtyteens", "sexworking"],
    gallery: ["url", "fragment"], performer: true, performerIsScene: true,
    helpers: renameHelper({ es: "Erotic Spice", fmf: "Forgive Me Father", lha: "Love Her Ass", pdt: "Pretty Dirty Teens", sw: "Sex Working" }),
    sceneFn: String.raw`function scene(obj) {
  const fixed = replace_all(obj, "studio", renameStudio);
  const name = dig(fixed, "studio", "name");
  const replacement = name === "Erotic Spice" ? "eroticspice.com" : name === "Forgive Me Father" ? "forgivemefather.com" : name === "Love Her Ass" ? "loveherass.com" : name === "Pretty Dirty Teens" ? "prettydirtyteens.com" : name === "Sex Working" ? "sexworking.com" : "deviante.com";
  return replace_all(fixed, "urls", url => url.replace("/scene/", "/video/").replace("deviante.com", replacement));
}`,
  },
  {
    id: "stash_digitalplayground", name: "Digital Playground", source: "DigitalPlayground/DigitalPlayground.py",
    hosts: ["digitalplayground.com", "digitalplaygroundnetwork.com"],
    search: ["digitalplayground"],
    gallery: ["url", "fragment"], performer: true, performerIsScene: true,
    helpers: renameHelper({ "DP Parody": "DP Parodies", dpw: "DP World", "Dpstar Sex Challenges": "Sex Challenges", Episodes: "Digital Playground Episodes" }),
    sceneFn: String.raw`function scene(obj) {
  const fixed = replace_all(obj, "studio", renameStudio);
  return replace_all(fixed, "urls", url => url.replace("/model/", "/modelprofile/").replace("/serie/", "/movie/"));
}`,
  },
  {
    id: "stash_erito", name: "Erito", source: "Erito/Erito.yml",
    hosts: ["erito.com"], search: ["erito"],
    gallery: ["url"], performer: true,
  },
  {
    id: "stash_fakehub", name: "FakeHub", source: "FakeHub/FakeHub.py",
    hosts: ["fakehub.com", "fakehostel.com", "faketaxi.com", "publicagent.com"],
    search: ["fakehub", "fakehostel", "faketaxi", "publicagent"],
    gallery: ["url", "fragment"], performer: true, performerIsScene: true,
    sceneFn: String.raw`function scene(obj) {
  const name = dig(obj, "studio", "name");
  const replacement = name === "Fake Hostel" ? "fakehostel.com" : name === "Fake Taxi" ? "faketaxi.com" : name === "Public Agent" ? "publicagent.com" : "fakehub.com";
  return replace_all(obj, "urls", url => url.replace("/model/", "/modelprofile/").replace("fakehub.com", replacement));
}`,
  },
  {
    id: "stash_gaywire", name: "Gay Wire", source: "GayWire/GayWire.py",
    hosts: ["gaywire.com", "guyselector.com"], search: ["gaywire", "guyselector"],
    gallery: ["url", "fragment"], performer: true, performerIsScene: true,
    helpers: mapConst("STUDIO_MAP", { "Its Gonna Hurt": "It's Gonna Hurt", Poundhisass: "Pound His Ass" }),
    sceneFn: String.raw`function scene(obj) {
  if (obj == null) return null;
  const domain = dig(obj, "studio", "name") === "Guy Selector" ? "www.guyselector.com" : "gaywire.com";
  let fixed = replace_all(obj, "urls", url => url.replace("www.bangbros.com", domain));
  fixed = replace_at(fixed, ["studio", "name"], name => STUDIO_MAP[name] || name);
  return replace_at(fixed, ["studio", "parent", "name"], () => "Gay Wire");
}`,
  },
  {
    id: "stash_hentaipros", name: "Hentai Pros", source: "HentaiPros/HentaiPros.yml",
    hosts: ["hentaipros.com"], search: ["hentaipros"],
    gallery: [], performer: true,
  },
  {
    id: "stash_killergram", name: "Killergram", source: "Killergram/Killergram.yml",
    hosts: ["killergram.com"], search: ["killergram"],
    gallery: ["url"], performer: false,
  },
  {
    id: "stash_letsdoeit", name: "LetsDoeIt", source: "LetsDoeIt/LetsDoeIt.py",
    hosts: ["amateureuro.com", "doe-tv.com", "forbondage.com", "mamacitaz.com", "transbella.com", "vipsexvault.com", "letsdoeit.com", "doegirls.com"],
    search: ["letsdoeit"],
    gallery: ["url"], performer: true, performerIsScene: true,
    helpers: renameHelper({ "Lets Doe It": "LetsDoeIt" }),
    sceneFn: String.raw`function scene(obj) {
  return replace_all(obj, "studio", renameStudio);
}`,
    redirectFn: String.raw`function redirect(url) {
  if (!url || !url.includes("doegirls.com")) return url;
  if (url.includes("/scene/")) return url.replace(/^https?:\/\/(www\.)?doegirls\.com/, "https://www.letsdoeit.com");
  return url;
}`,
  },
  {
    id: "stash_men", name: "Men.com", source: "Men/Men.py",
    hosts: ["men.com", "mennetwork.com", "bigdicksatschool.com", "godsofmen.com", "jizzorgy.com", "menofuk.com", "str8togay.com", "thegayoffice.com", "toptobottom.com", "twinkpop.com"],
    search: ["men", "bigdicksatschool", "godsofmen", "jizzorgy", "menofuk", "str8togay", "thegayoffice", "toptobottom", "twinkpop"],
    gallery: ["url", "fragment"], performer: true, performerIsScene: true,
    helpers: mapConst("STUDIO_MAP", { tp: "TwinkPop", Men: "Men.com" }),
    sceneFn: String.raw`function scene(obj) {
  let fixed = replace_at(obj, ["studio", "name"], name => STUDIO_MAP[name] || name);
  fixed = replace_at(fixed, ["studio", "parent", "name"], name => STUDIO_MAP[name] || name);
  const twink = dig(fixed, "studio", "name") === "TwinkPop";
  const scenePath = twink ? "/video/" : "/sceneid/";
  const modelPath = twink ? "/pornstar/" : "/modelprofile/";
  const domain = twink ? "twinkpop.com" : "men.com";
  return replace_all(fixed, "urls", url => url.replace("/scene/", scenePath).replace("/model/", modelPath).replace("men.com", domain));
}`,
  },
  {
    id: "stash_metrohd", name: "Metro HD", source: "MetroHD/MetroHD.py",
    hosts: ["metrohd.com", "devianthardcore.com", "familyhookups.com", "girlgrind.com", "kinkyspa.com", "shewillcheat.com"],
    search: ["devianthardcore", "familyhookups", "girlgrind", "kinkyspa", "shewillcheat", "metrohd"],
    gallery: ["url", "fragment"], performer: true, performerIsScene: true,
    helpers: renameHelper({ "Family Hook Ups": "Family Hookups", Metro: "Metro HD" }),
    sceneFn: String.raw`function scene(obj) {
  const fixed = replace_all(obj, "urls", url => url.replace(/\/\/(www\.)?(metro|devianthardcore|familyhookups|girlgrind|kinkyspa|shewillcheat)\.com/, "//www.metrohd.com"));
  return replace_all(fixed, "studio", renameStudio);
}`,
  },
  {
    id: "stash_milehighmedia_biandtrans", name: "Mile High Media (Bi and Trans)", source: "MileHighMedia_BiandTrans/MileHighMedia_BiandTrans.py",
    hosts: ["biempire.com", "transsensual.com"], search: ["biempire", "transsensual", "milehighmedia"],
    gallery: ["url", "fragment"], performer: true, performerIsScene: true,
    helpers: renameHelper({ BIEmpire: "Bi Empire" }),
    sceneFn: String.raw`function scene(obj) {
  const fixed = replace_all(obj, "studio", renameStudio);
  const name = dig(fixed, "studio", "name");
  const replacement = name === "Bi Empire" ? "biempire.com" : name === "Transsensual" ? "transsensual.com" : "milehighmedia.com";
  return replace_all(fixed, "urls", url => url.replace("milehigh.com", replacement));
}`,
  },
  {
    id: "stash_milehighmedia_gay", name: "Mile High Media (Gay)", source: "MileHighMedia_Gay/MileHighMedia_Gay.py",
    hosts: ["iconmale.com", "noirmale.com", "taboomale.com"], search: ["iconmale", "noirmale", "taboomale"],
    gallery: ["url", "fragment"], performer: true, performerIsScene: true,
    sceneFn: String.raw`function scene(obj) {
  const name = dig(obj, "studio", "name");
  const replacement = name === "Icon Male" ? "iconmale.com" : name === "Noir Male" ? "noirmale.com" : "milehighmedia.com";
  return replace_all(obj, "urls", url => url.replace("milehigh.com", replacement));
}`,
  },
  {
    id: "stash_milehighmedia_straight", name: "Mile High Media (Straight)", source: "MileHighMedia_Straight/MileHighMedia_Straight.py",
    hosts: ["adultmobile.com", "milehighmedia.com", "dilfed.com", "doghousedigital.com", "familysinners.com", "milfed.com", "realityjunkies.com", "sweetsinner.com", "sweetheartvideo.com"],
    search: ["dilfed", "doghousedigital", "familysinners", "milfed", "realityjunkies", "sweetsinner", "sweetheartvideo", "milehighmedia"],
    gallery: ["url", "fragment"], performer: true, performerIsScene: true, hub: "adultmobile",
    helpers: renameHelper({ dlf: "Dilfed", DogHouseDigital: "Doghouse Digital", LesbianOlderYounger: "Lesbian Older Younger", SweetHeartVideo: "Sweetheart Video", SweetSinner: "Sweet Sinner", RealityJunkies: "Reality Junkies" }),
    sceneFn: String.raw`function scene(obj) {
  const fixed = replace_all(obj, "studio", renameStudio);
  const name = dig(fixed, "studio", "name");
  const replacement = name === "Dilfed" ? "dilfed.com" : name === "Doghouse Digital" ? "doghousedigital.com" : name === "Family Sinners" ? "familysinners.com" : name === "Milfed" || name === "Lesbian Older Younger" ? "milfed.com" : name === "Reality Junkies" ? "realityjunkies.com" : name === "Sweet Sinner" ? "sweetsinner.com" : name === "Sweetheart Video" ? "sweetheartvideo.com" : "milehighmedia.com";
  return replace_all(fixed, "urls", url => url.replace("milehigh.com", replacement));
}`,
  },
  {
    id: "stash_mofos", name: "Mofos", source: "Mofos/Mofos.py",
    hosts: ["hesgotrizz.com", "iknowthatgirl.com", "letstryanal.com", "mofos.com", "mofosnetwork.com", "publicpickups.com"],
    search: ["mofos"],
    gallery: ["url", "fragment"], performer: true, performerIsScene: true,
    helpers: mapConst("STUDIO_MAP", { lpi: "Let's Post It", "Lets Try Anal": "Let's Try Anal" }),
    sceneFn: String.raw`function scene(obj) {
  const fixed = replace_at(obj, ["studio", "name"], name => STUDIO_MAP[name] || name);
  const domain = dig(fixed, "studio", "name") === "I Know That Girl" ? "iknowthatgirl.com" : "mofos.com";
  return replace_all(fixed, "urls", url => url.replace("mofos.com", domain));
}`,
  },
  {
    id: "stash_mypervyfamily", name: "MyPervyFamily", source: "mypervyfamily/mypervyfamily.py",
    hosts: ["mypervyfamily.com"], search: ["mypervyfamily"],
    gallery: ["url", "fragment"], performer: true,
    helpers: 'const SITE = "https://www.mypervyfamily.com";',
    sceneFn: String.raw`function scene(obj, raw) {
  const fixed = replace_at(obj, ["studio", "parent"], () => ({ name: "Manipulative Media" }));
  const renamed = replace_all(fixed, "urls", url => url.replace("https://www.leviproductions.com", SITE));
  return { ...renamed, urls: [SITE + "/video/" + raw.id + "/" + slugify(raw.title)] };
}`,
    performerFn: String.raw`function performer(obj, raw) {
  return { ...obj, urls: [SITE + "/model/" + raw.id + "/" + slugify(raw.name)] };
}`,
  },
  {
    id: "stash_nextdoorhobby", name: "NextDoorHobby", source: "NextDoorHobby/NextDoorHobby.py",
    hosts: ["nextdoorhobby.com"], search: ["nextdoorhobby"],
    gallery: ["url", "fragment"], performer: true, performerIsScene: true,
    sceneFn: String.raw`function scene(obj) {
  return replace_at(obj, ["studio"], () => ({ name: "Next Door Hobby", urls: ["https://www.nextdoorhobby.com"] }));
}`,
  },
  {
    id: "stash_propertysex", name: "Property Sex", source: "PropertySex/PropertySex.py",
    hosts: ["propertysex.com", "househumpers.com"], search: ["propertysex", "househumpers"],
    gallery: ["url", "fragment"], performer: true, performerIsScene: true,
    sceneFn: String.raw`function scene(obj) {
  const domain = dig(obj, "studio", "name") === "House Humpers" ? "househumpers.com" : "propertysex.com";
  return replace_all(obj, "urls", url => url.replace("propertysex.com", domain));
}`,
  },
  {
    id: "stash_realitydudes", name: "Reality Dudes", source: "RealityDudes/RealityDudes.py",
    hosts: ["realitydudes.com", "realitydudesnetwork.com", "papi.com"], search: ["realitydudes", "papi"],
    gallery: ["url", "fragment"], performer: true, performerIsScene: true,
    sceneFn: String.raw`function scene(obj) {
  return replace_all(obj, "urls", url => url.replace("www.papi.com/", "www.realitydudes.com/"));
}`,
    filterFn: String.raw`function filter(obj) {
  return (obj.urls || []).some(url => url.includes("realitydudes.com/"));
}`,
  },
  {
    id: "stash_realitykings", name: "Reality Kings", source: "RealityKings/RealityKings.py",
    hosts: ["8thstreetlatinas.com", "bignaturals.com", "cumfiesta.com", "daredorm.com", "eurosexparties.com", "gfleaks.com", "happytugs.com", "hdlove.com", "hornybirds.com", "hotgirlsgame.com", "lilhumpers.com", "lookathernow.com", "mikeinbrazil.com", "mikesapartment.com", "milfhunter.com", "momsbangteens.com", "momslickteens.com", "moneytalks.com", "monstercurves.com", "pure18.com", "realitykings.com", "realitykingsnetwork.com", "rk.com", "rkprime.com", "sneakysex.com", "teenslovehugecocks.com", "welivetogether.com", "workmeharder.com"],
    search: ["realitykings", "lookathernow"],
    gallery: ["url", "fragment"], performer: true, performerIsScene: true,
    helpers: mapConst("STUDIO_MAP", { rks: "RK Shorts" }),
    sceneFn: String.raw`function scene(obj) {
  const fixed = replace_at(obj, ["studio", "name"], name => STUDIO_MAP[name] || name);
  const domain = dig(fixed, "studio", "name") === "Look At Her Now" ? "lookathernow.com" : "realitykings.com";
  return replace_all(fixed, "urls", url => url.replace("realitykings.com", domain));
}`,
  },
  {
    id: "stash_seancody", name: "Sean Cody", source: "SeanCody/SeanCody.py",
    hosts: ["seancody.com"], search: ["seancody"],
    gallery: ["url", "fragment"], performer: true, performerIsScene: true,
    sceneFn: String.raw`function scene(obj, raw) {
  if ((dig(raw, "brand") || "seancody") !== "seancody") return obj;
  return replace_at(obj, ["studio"], () => ({ name: "Sean Cody" }));
}`,
    filterFn: String.raw`function filter(obj) {
  return (obj.urls || []).some(url => url.includes("seancody.com/"));
}`,
  },
  {
    id: "stash_sexyhub", name: "Sexy Hub", source: "SexyHub/SexyHub.py",
    hosts: ["danejones.com", "sexyhub.com", "lesbea.com"], search: ["sexyhub", "danejones", "lesbea"],
    gallery: ["url", "fragment"], performer: true, performerIsScene: true,
    sceneFn: String.raw`function scene(obj) {
  const name = dig(obj, "studio", "name");
  const replacement = name === "Dane Jones" ? "danejones.com" : name === "Lesbea" ? "lesbea.com" : "sexyhub.com";
  const fixed = replace_all(obj, "urls", url => url.replace("/model/", "/modelprofile/").replace("sexyhub.com", replacement));
  return replace_at(fixed, ["studio", "parent", "name"], parent => parent === "SexyHub" ? "Sexy Hub" : parent);
}`,
  },
  {
    id: "stash_squirted", name: "Squirted", source: "Squirted/Squirted.yml",
    hosts: ["squirted.com"], search: ["squirted"],
    gallery: ["url"], performer: true,
  },
  {
    id: "stash_transangels", name: "Trans Angels", source: "TransAngels/TransAngels.py",
    hosts: ["transangels.com", "transangelsnetwork.com", "transharder.com"], search: ["transangels", "transharder"],
    gallery: ["url", "fragment"], performer: true, performerIsScene: true,
    helpers: mapConst("STUDIO_MAP", { TransAngels: "Trans Angels" }),
    sceneFn: String.raw`function scene(obj) {
  const fixed = replace_at(obj, ["studio", "name"], name => STUDIO_MAP[name] || name);
  return replace_at(fixed, ["studio", "parent", "name"], name => STUDIO_MAP[name] || name);
}`,
    filterFn: String.raw`function filter(obj) {
  return (obj.urls || []).some(url => url.includes("transangels.com/") || url.includes("transharder.com/"));
}`,
  },
  {
    id: "stash_trueamateurs", name: "True Amateurs", source: "TrueAmateurs/TrueAmateurs.yml",
    hosts: ["trueamateurs.com"], search: ["trueamateurs"],
    gallery: ["url"], performer: true,
  },
  {
    id: "stash_tube8vip", name: "Tube8Vip", source: "Tube8Vip/Tube8Vip.py",
    hosts: ["tube8vip.com"], search: ["tube8vip"],
    gallery: ["url", "fragment"], performer: true, performerIsScene: true,
    sceneFn: String.raw`function scene(obj, raw) {
  const fixed = replace_all(obj, "urls", url => url.replace("elite.com", "tube8vip.com"));
  if (dig(raw, "brand") !== "elite") return fixed;
  return replace_at(fixed, ["studio"], () => ({ name: "Premium - Channel" }));
}`,
    filterFn: String.raw`function filter(obj) {
  return (obj.urls || []).some(url => url.includes("tube8vip.com/"));
}`,
  },
  {
    id: "stash_twistys", name: "Twistys", source: "Twistys/Twistys.py",
    hosts: ["twistys.com", "twistysnetwork.com"], search: ["twistys"],
    gallery: ["url", "fragment"], performer: true, performerIsScene: true,
    helpers: [
      mapConst("STUDIO_MAP", { twistys: "Twistys", TwistysHard: "Twistys Hard", whengirlsplay: "When Girls Play" }),
      mapConst("SECONDARY", { bo: "Busty Ones", ef: "Euro Foxes" }),
    ].join("\n"),
    sceneFn: String.raw`function scene(obj, raw) {
  const name = dig(obj, "studio", "name");
  const collections = dig(raw, "collections") || [];
  let studioName = STUDIO_MAP[name] || name;
  for (const collection of collections) {
    if (SECONDARY[collection.shortName]) { studioName = SECONDARY[collection.shortName]; break; }
  }
  const studio = { name: studioName };
  if (studioName !== "Twistys") studio.parent = { name: "Twistys" };
  return replace_at(obj, ["studio"], () => studio);
}`,
  },
  {
    id: "stash_voyr", name: "Voyr", source: "Voyr/Voyr.yml",
    hosts: ["voyr.com"], search: ["voyr"],
    gallery: ["url"], performer: true,
  },
  {
    id: "stash_whynotbi", name: "Why Not Bi", source: "WhyNotBi/WhyNotBi.py",
    hosts: ["whynotbi.com"], search: ["whynotbi"],
    gallery: ["url", "fragment"], performer: true, performerIsScene: true,
    sceneFn: String.raw`function scene(obj) {
  return replace_at(obj, ["studio"], () => ({ name: "Why Not Bi" }));
}`,
    filterFn: String.raw`function filter(obj) {
  return (obj.urls || []).some(url => url.includes("whynotbi.com/"));
}`,
  },
  {
    id: "stash_touchmywife", name: "TouchMyWife", source: "touchmywife/touchmywife.py",
    hosts: ["touchmywife.com"], search: ["touchmywife"],
    gallery: ["url", "fragment"], performer: true,
    helpers: 'const SITE = "https://www.touchmywife.com";',
    sceneFn: String.raw`function scene(obj, raw) {
  const fixed = replace_at(obj, ["studio", "parent"], () => ({ name: "Manipulative Media" }));
  const renamed = replace_all(fixed, "urls", url => url.replace("https://www.leviproductions.com", SITE));
  return { ...renamed, urls: [SITE + "/video/" + raw.id + "/" + slugify(raw.title)] };
}`,
    performerFn: String.raw`function performer(obj, raw) {
  return { ...obj, urls: [SITE + "/model/" + raw.id + "/" + slugify(raw.name)] };
}`,
  },
];

function domains(site) {
  const set = new Set();
  const add = host => {
    const clean = String(host).toLowerCase();
    if (!/^[a-z0-9.-]+$/.test(clean) || !clean.includes(".") || clean.endsWith(".")) return;
    set.add(clean);
    set.add(clean.startsWith("www.") ? clean.slice(4) : "www." + clean);
  };
  for (const host of site.hosts) add(host);
  for (const label of site.search) { add("www." + label + ".com"); add(label + ".com"); }
  if (site.hub) { add("www." + site.hub + ".com"); add(site.hub + ".com"); }
  set.add("site-api.project1service.com");
  return [...set].sort();
}

function sha(site) {
  try {
    return createHash("sha256").update(readFileSync(join(upstream, site.source))).digest("hex");
  } catch {
    return "";
  }
}

function render(site) {
  const digest = sha(site);
  const lines = [];
  lines.push("// SPDX-License-Identifier: AGPL-3.0-only");
  lines.push(`// Adapted from stashapp/CommunityScrapers scrapers/${site.source.split("/")[0]}/${site.source.split("/")[1]}.`);
  lines.push(`// Upstream commit: ${COMMIT}.${digest ? " Upstream sha256: " + digest + "." : ""}`);
  lines.push("// Generated by tools/stash_aylo.mjs; manual edits are not preserved.");
  lines.push("// Modified: native QuickJS port of the shared AyloAPI REST client with TMDB-style output.");
  lines.push("// Note: group (movie/serie) scraping is not ported; this service has no group resource.");
  lines.push('import { aylo, dig, replace_all, replace_at, slugify } from "@media/core";');
  lines.push("");
  const capabilities = [`media: ["search", "fragment", "url"]`];
  if (site.gallery.length) capabilities.push("gallery: " + JSON.stringify(site.gallery).replace(/,/g, ", "));
  if (site.performer) capabilities.push(`performer: ["search", "fragment", "url"]`);
  lines.push("export const manifest = {");
  lines.push(`  id: ${JSON.stringify(site.id)}, name: ${JSON.stringify(site.name)}, version: "1.0.0",`);
  lines.push(`  category: "adult", domains: ${JSON.stringify(domains(site))}, default_enabled: false,`);
  lines.push(`  capabilities: { ${capabilities.join(", ")} },`);
  lines.push("};");
  lines.push("");
  if (site.helpers) { lines.push(site.helpers); lines.push(""); }
  if (site.sceneFn) { lines.push(site.sceneFn); lines.push(""); }
  if (site.performerFn) { lines.push(site.performerFn); lines.push(""); }
  if (site.redirectFn) { lines.push(site.redirectFn); lines.push(""); }
  if (site.filterFn) { lines.push(site.filterFn); lines.push(""); }
  const config = ["const CONFIG = {", `  search: ${JSON.stringify(site.search).replace(/,/g, ", ")}`];
  if (site.hub) config.push(`, hub: ${JSON.stringify(site.hub)}`);
  config[config.length - 1] += ",";
  if (site.sceneFn) config.push("  scene,");
  if (site.performerFn) config.push("  performer,");
  else if (site.performerIsScene && site.sceneFn) config.push("  performer: scene,");
  if (site.redirectFn) config.push("  redirect,");
  if (site.filterFn) config.push("  filter,");
  config.push("};");
  lines.push(config.join("\n"));
  lines.push("");
  lines.push("export async function search(ctx) { return aylo.scene_search(ctx, CONFIG); }");
  lines.push("export async function fragment(ctx) { return aylo.scene_fragment(ctx, CONFIG); }");
  lines.push("export async function url(ctx) { return aylo.scene_url(ctx, CONFIG); }");
  if (site.gallery.includes("url")) lines.push("export async function gallery_url(ctx) { return aylo.gallery_url(ctx, CONFIG); }");
  if (site.gallery.includes("fragment")) lines.push("export async function gallery_fragment(ctx) { return aylo.gallery_fragment(ctx, CONFIG); }");
  if (site.performer) {
    lines.push("export async function performer_search(ctx) { return aylo.performer_search(ctx, CONFIG); }");
    lines.push("export async function performer_fragment(ctx) { return aylo.performer_fragment(ctx, CONFIG); }");
    lines.push("export async function performer_url(ctx) { return aylo.performer_url(ctx, CONFIG); }");
  }
  lines.push("");
  return lines.join("\n");
}

for (const site of SITES) {
  const target = join(root, "scripts", site.id + ".js");
  writeFileSync(target, render(site));
  process.stdout.write(`generated ${site.id}.js (${domains(site).length} domains)\n`);
}
console.log(`wrote ${SITES.length} scripts`);
