// SPDX-License-Identifier: AGPL-3.0-only
// Adapted from stashapp/CommunityScrapers scrapers/VNAGirls/VNAGirls.py.
// Upstream commit: 1564334cf827c97e9d5c0a247823b6eedac444ca.
// Upstream sha256: VNAGirls.py 9f654f3d0c67faa32d71f7de592bbb734fe4ef983252fc9803e3e9daaded2513,
//                 VNAGirls.yml 2ee2192cd62bfb97d9e2a1dc2bc4bc8ac19169eee9e376606b2c0c6493713239.
// Modified: native QuickJS port using the @media/core XPath bridge.
// Notes (limitations):
//   - lxml's `make_links_absolute(resolve_base_href=True)` and `drop_tree()` are
//     reproduced by resolving asset URLs against the page origin and by removing
//     nested <h3>/<h4> markup from the description/section text.
//   - Upstream attaches a "{name: VNA Girls}" studio parent except for two sites;
//     this model's production_companies has no parent field, so it is dropped.
import { clean, http, item, parse_date, xpath } from "@media/core";

const SITES = [
  "angelinacastrolive.com", "bestoftealconrad.com", "blownbyrone.com", "bobbiedenlive.com",
  "carmenvalentina.com", "charleechaselive.com", "deauxmalive.com", "foxxedup.com",
  "fuckedfeet.com", "girlgirlmania.com", "itscleolive.com", "jelenajensen.com",
  "juliaannlive.com", "kimberleelive.com", "kink305.com", "maggiegreenlive.com",
  "majorhotwife.com", "maxinex.com", "nikkibenz.com", "ninakayy.com", "pennypaxlive.com",
  "povmania.com", "romemajor.com", "rubberdoll.net", "samanthagrace.net", "sarajay.com",
  "sexmywife.com", "shandafay.com", "siripornstar.com", "sophiedeelive.com",
  "sunnylanelive.com", "vickyathome.com",
];

const STUDIOS = {
  "angelinacastrolive.com": "Angelina Castro",
  "bestoftealconrad.com": "Best of Teal Conrad",
  "blownbyrone.com": "Blown By Rone",
  "bobbiedenlive.com": "Bobbi Eden Live",
  "carmenvalentina.com": "Carmen Valentina",
  "charleechaselive.com": "Charlee Chase",
  "deauxmalive.com": "Deauxma Live",
  "foxxedup.com": "FoXXedUp",
  "fuckedfeet.com": "Fucked Feet",
  "girlgirlmania.com": "Girl Girl Mania",
  "itscleolive.com": "It's Cleo Live",
  "jelenajensen.com": "Jelena Jensen",
  "juliaannlive.com": "Julia Ann Live",
  "kimberleelive.com": "Kimber Lee Live",
  "kink305.com": "Kink305",
  "maggiegreenlive.com": "Maggie Green Live",
  "majorhotwife.com": "Major Hotwife",
  "maxinex.com": "MaxineX",
  "nikkibenz.com": "Nikki Benz",
  "ninakayy.com": "Nina Kayy",
  "pennypaxlive.com": "Penny Pax Live",
  "povmania.com": "POV Mania",
  "romemajor.com": "Rome Major",
  "rubberdoll.net": "RubberDoll.net",
  "samanthagrace.net": "Samantha Grace",
  "sarajay.com": "Sara Jay",
  "sexmywife.com": "Sex My Wife",
  "shandafay.com": "Shanda Fay",
  "siripornstar.com": "Siri Pornstar",
  "sophiedeelive.com": "Sophie Dee",
  "sunnylanelive.com": "Sunny Lane",
  "vickyathome.com": "Vicky at Home",
};

export const manifest = {
  id: "stash_vnagirls", name: "VNA Girls", version: "1.0.0",
  category: "adult", default_enabled: false,
  domains: SITES.flatMap(domain => [domain, `www.${domain}`]),
  capabilities: { media: ["url"] },
};

function domain_from_url(url) {
  const match = /^[A-Za-z]+:\/\/([^/?#]+)/.exec(String(url));
  if (!match) return "";
  return match[1].toLowerCase().replace(/:\d+$/, "").replace(/^www\./, "");
}

function origin_from_url(url) {
  const match = /^([A-Za-z]+:\/\/[^/?#]+)/.exec(String(url));
  return match ? match[1] : "";
}

// The pages set <base href="/">; resolve relative assets against the origin.
function asset_url(src, origin) {
  const value = String(src || "");
  if (!value) return "";
  if (/^[A-Za-z][A-Za-z0-9+.-]*:/.test(value)) return value;
  if (value.startsWith("//")) return `https:${value}`;
  return `${origin}/${value.replace(/^\.?\//, "")}`;
}

function decode_entities(text) {
  return text
    .replace(/&nbsp;/gi, " ").replace(/&#160;/g, " ")
    .replace(/&quot;/gi, '"').replace(/&#0?39;/g, "'").replace(/&apos;/gi, "'")
    .replace(/&lt;/gi, "<").replace(/&gt;/gi, ">").replace(/&amp;/gi, "&");
}

// lxml `drop_tree()` removes nested headings; reproduce it on the raw markup,
// then strip tags and collapse whitespace (the item() helper flattens overview).
function details_from(markup) {
  if (!markup) return null;
  let text = markup.replace(/<h[34]\b[^>]*>[\s\S]*?<\/h[34]>/gi, "");
  text = text.replace(/<br\s*\/?>/gi, " ").replace(/<[^>]*>/g, "");
  text = decode_entities(text).replace(/\s+/g, " ").trim();
  return text || null;
}

function heading_text(node) {
  return node ? clean(node.text) : "";
}

function drop_nested(text, headings) {
  let out = text;
  for (const heading of headings) {
    if (heading && out.includes(heading)) out = out.replace(heading, " ");
  }
  return clean(out);
}

function comma_list(text) {
  return text.split(",").map(part => clean(part)).filter(Boolean);
}

function parse_scene_date(text) {
  if (!text) return null;
  const match = /([A-Za-z]+) (\d{1,2})(?:st|nd|rd|th)? (\d{4})/.exec(clean(text));
  if (!match) return null;
  try {
    return parse_date(`${match[1]} ${match[2]} ${match[3]}`, "January 2 2006");
  } catch {
    return null;
  }
}

export async function url(ctx) {
  const source = String(ctx.url || "");
  const origin = origin_from_url(source);
  const page = await http(ctx, source);
  const content = xpath(page, '//*[contains(@class, "customcontent")]')[0];
  if (!content) throw new Error("未找到场景内容");

  const h3 = xpath(content, ".//h3");
  const h4 = xpath(content, ".//h4");

  let title = heading_text(xpath(content, ".//h1")[0]);
  if (!title) title = clean(xpath(page, "//head/title/text()")[0]?.text || "");
  if (!title) throw new Error("未找到场景标题");

  const description = xpath(content, './/*[contains(@class, "customhcolor2")]')[0];
  const overview = details_from(description ? description.html : "");

  let release = null;
  for (const node of xpath(
    page,
    '//*[contains(@class, "date-and-covers")]//*[contains(concat(" ", normalize-space(@class), " "), " date ")]/text()',
  )) {
    release = parse_scene_date(node.text);
    if (release) break;
  }

  const performers = h3.length
    ? comma_list(drop_nested(h3[0].text, h4.map(heading_text).filter(Boolean)))
    : [];
  const tags = h4.length ? comma_list(heading_text(h4[0])) : [];

  let image = null;
  const posters = xpath(page, '//img[contains(@src, "sd3.php?show=file")]/@src');
  if (posters.length) {
    image = asset_url(posters[0].text, origin) || null;
  } else {
    const trailer = xpath(page, '//video[starts-with(@id, "trailer_")]/@id');
    if (trailer.length) {
      const path = `/sd3.php?show=file&path=/videos/${trailer[0].text.replace(/^trailer_/, "")}/thumb_1.jpg`;
      image = asset_url(path, origin) || null;
    }
  }

  const studio = STUDIOS[domain_from_url(source)];
  const extra = {
    media_type: "video",
    catalog_number: null,
    overview,
    release_date: release,
    poster_path: image,
    runtime: null,
    genres: tags.map(name => ({ id: null, name })),
    production_companies: studio
      ? [{ id: null, name: studio, logo_path: null, origin_country: null }]
      : [],
    credits: {
      cast: performers.map((name, order) => ({
        id: null, name, order, character: null, profile_path: null,
      })),
      crew: [],
    },
  };
  return item(source, title, source, extra);
}
