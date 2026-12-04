// SPDX-License-Identifier: AGPL-3.0-only
// Adapted from stashapp/CommunityScrapers scrapers/Babepedia/Babepedia.py.
// Upstream commit: 1564334cf827c97e9d5c0a247823b6eedac444ca.
// Upstream sha256: Babepedia.py 1caae91c1fba224d4a4edbd7b1ccf29c23c51631dcde80d84146abed7c4dbf5e,
//                 Babepedia.yml e3ead32fb5864c8024a0f69066f251ad82eceb0a1c5641d4fc84ad7840633db7.
// Modified: native QuickJS port reading the biography table through the XPath bridge.
// Notes (limitations):
//   - Upstream downloads gallery images and embeds them as data URIs (to bypass
//     Cloudflare). This service stores a single image URL, so `image` is the first
//     main-gallery / user-upload href resolved against the site root.
//   - A performer with only a birth year (no day/month) has no representable
//     `birth_date` (the model needs YYYY-MM-DD), so it is left null.
//   - `fake_tits` (Boobs) and career start/end have no model field and are dropped.
import { absolute, clean, http, json, parse_date, query, xpath } from "@media/core";

const BASE_URL = "https://www.babepedia.com";
const HOST = "babepedia.com";

const ETHNICITIES = {
  caucasian: "Caucasian", white: "Caucasian", black: "Black", asian: "Asian",
  indian: "Indian", latin: "Latin", latina: "Latin", "middle eastern": "Middle Eastern",
  middle_eastern: "Middle Eastern", mixed: "Mixed", other: "Other",
};
const EYE_COLORS = {
  blue: "Blue", brown: "Brown", green: "Green", grey: "Grey", gray: "Grey",
  hazel: "Hazel", red: "Red",
};
const HAIR_COLORS = {
  blond: "Blonde", blonde: "Blonde", brown: "Brunette", brunette: "Brunette",
  black: "Black", red: "Red", auburn: "Auburn", grey: "Grey", gray: "Grey",
  white: "White", bald: "Bald", various: "Various", other: "Other",
};

export const manifest = {
  id: "stash_babepedia", name: "Babepedia", version: "1.0.0",
  category: "adult", default_enabled: false,
  domains: [HOST, `www.${HOST}`],
  capabilities: { performer: ["search", "url"] },
};

function host_of(url) {
  const match = /^[A-Za-z][A-Za-z0-9+.-]*:\/\/([^/?#]+)/.exec(String(url));
  return match ? match[1].toLowerCase().replace(/:\d+$/, "").replace(/^www\./, "") : "";
}

function require_host(url) {
  if (host_of(url) !== HOST) throw new Error("不是受支持的站点");
}

function bio_field(page, label, selector = "") {
  const nodes = xpath(page, `//span[contains(text(), "${label}")]/following-sibling::span${selector}/text()`);
  return nodes.length ? clean(nodes[0].text) : null;
}

function babepedia_date(text) {
  const match = /(\d+)(?:st|nd|rd|th) of (\w+) (\d{4})/.exec(String(text || ""));
  if (!match) return null;
  try {
    return parse_date(`${match[1]} ${match[2]} ${match[3]}`, "2 January 2006");
  } catch {
    return null;
  }
}

function to_ethnicity(value) {
  if (!value) return null;
  const normalized = clean(value).toLowerCase();
  return ETHNICITIES[normalized] || (normalized.includes("mixed") ? "Mixed" : null);
}

function number_match(value, pattern) {
  const match = value ? new RegExp(pattern).exec(value) : null;
  return match ? Number(match[1]) : null;
}

function truncate(value, limit) {
  if (value == null) return null;
  return value.length > limit ? value.slice(0, limit) : value;
}

function performer_from_page(page, source) {
  const nameNode = xpath(page, '//h1[@id="babename"]')[0];
  const name = nameNode ? clean(nameNode.text) : "";
  if (!name) throw new Error("未找到演员姓名");

  const aka = xpath(page, '//h2[@id="aka"][1]/text()')[0];
  const aliases = aka ? clean(aka.text).split(" - ").map(part => part.trim()).filter(Boolean) : [];

  const born = xpath(page, '//span[contains(text(), "Born:")]/following-sibling::span/a')
    .map(node => clean(node.text));
  let birth_date = null;
  if (born.length === 2) birth_date = babepedia_date(`${born[0]} ${born[1]}`);

  const died = bio_field(page, "Died");
  const death_date = died ? babepedia_date(died) : null;

  const flag = xpath(page, '//span[contains(text(), "Nationality")]/following-sibling::span//span[contains(@class, "fi-")]/@class')[0];
  const flagMatch = flag ? /fi fi-([a-z]{2})/.exec(flag.text) : null;
  const country = flagMatch ? flagMatch[1].toUpperCase() : null;

  const ethnicityValue = bio_field(page, "Ethnicity", "/a");
  const eyeValue = bio_field(page, "Eye color", "/a");
  const hairValue = bio_field(page, "Hair color", "/a");
  const heightValue = bio_field(page, "Height");
  const weightValue = bio_field(page, "Weight");
  const measurementsValue = bio_field(page, "Measurements");
  const cupValue = bio_field(page, "Bra/cup size");

  let measurements = null;
  if (measurementsValue) {
    const cup = cupValue ? cupValue.trim() : "";
    const cupMatch = /\d+[–-](\d+)[–-](\d+)/.exec(measurementsValue);
    if (cup && cupMatch) measurements = `${cup}-${cupMatch[1]}-${cupMatch[2]}`;
    else measurements = measurementsValue.replace(/ \($/, "");
  }

  const tattoos = bio_field(page, "Tattoos");
  const piercings = bio_field(page, "Piercings");
  const bio = xpath(page, '//p[@id="biotext"]')[0];

  const urls = [source];
  for (const node of xpath(page, '//div[@id="socialicons"]/a/@href')) {
    let href = clean(node.text);
    href = href.replace(/^(?:https:\/\/www\.babepedia\.com)?\/onlyfans\//, "https://onlyfans.com/");
    if (/^https?:/i.test(href)) urls.push(href);
  }

  const imageHrefs = [
    ...xpath(page, '//div[@id="profbox2"]//a[@class="img"]/@href'),
    ...xpath(page, '//div[contains(@class, "useruploads2")]//a[@class="img"]/@href'),
  ].map(node => clean(node.text)).filter(Boolean);
  let image = null;
  if (imageHrefs.length) {
    try {
      image = absolute(imageHrefs[0], BASE_URL);
    } catch {
      image = null;
    }
  }

  return {
    id: source,
    name,
    aliases,
    urls,
    image,
    gender: "female",
    birth_date,
    death_date,
    ethnicity: to_ethnicity(ethnicityValue),
    country,
    eye_color: eyeValue ? EYE_COLORS[eyeValue.toLowerCase()] || null : null,
    hair_color: hairValue ? HAIR_COLORS[hairValue.toLowerCase()] || null : null,
    height: number_match(heightValue, "(\\d+) cm"),
    weight: number_match(weightValue, "(\\d+) kg"),
    measurements: truncate(measurements, 128),
    tattoos: tattoos && tattoos !== "None" ? truncate(tattoos, 2048) : null,
    piercings: piercings && piercings !== "None" ? truncate(piercings, 2048) : null,
    overview: bio ? truncate(clean(bio.text), 4096) || null : null,
  };
}

export async function performer_url(ctx) {
  const source = String(ctx.url || "");
  require_host(source);
  const page = await http(ctx, source);
  return performer_from_page(page, source);
}

export async function performer_search(ctx) {
  const keyword = String(ctx.keyword || "").trim();
  if (!keyword) return [];
  const term = keyword.replace(/-/g, " ");
  let rows;
  try {
    rows = await json(ctx, `${BASE_URL}/ajax-search.php?${query({ term })}`);
  } catch {
    return [];
  }
  if (!Array.isArray(rows)) return [];
  const results = [];
  for (const row of rows) {
    if (!row || row.type === "search") continue;
    const value = String(row.value || "");
    const label = String(row.label || "").trim();
    if (!value || !label) continue;
    const url = `${BASE_URL}/babe/${value.replace(/ /g, "_")}`;
    results.push({ id: url, name: label, urls: [url] });
  }
  return results;
}
