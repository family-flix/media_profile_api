// SPDX-License-Identifier: AGPL-3.0-only
// Adapted from stashapp/CommunityScrapers scrapers/MilitaryClassified/MilitaryClassified.py.
// Upstream commit: 1564334cf827c97e9d5c0a247823b6eedac444ca.
// Upstream sha256: MilitaryClassified.py bf7ee9ceff8514dd587c18bec4dc3f77e28ce2f40740c652ab0c4a3b8e6db1fc,
//                 MilitaryClassified.yml d945462743932699bb978e9773dd499f5d048614f53116fb1f76d9977f162b62.
// Modified: native QuickJS port using the @media/core XPath bridge.
// Notes (limitations):
//   - Upstream fetches the poster and embeds it as a base64 data URI to bypass
//     hotlink protection; this service can only return URLs, so the raw poster
//     URL is kept in `poster_path`.
//   - Upstream sets `director`; the medium model has no such field, so the
//     director is preserved as a `credits.crew` entry with job "Director".
import { absolute, http, item, xpath } from "@media/core";

export const manifest = {
  id: "stash_militaryclassified", name: "Military Classified", version: "1.0.0",
  category: "adult", domains: ["militaryclassified.com", "www.militaryclassified.com"],
  default_enabled: false, capabilities: { media: ["url"] },
};

const BASE_URL = "https://militaryclassified.com";
const STUDIO = "Military Classified";
const DIRECTOR = "Rob Navarro";
const SPECIAL_PERFORMER_NAMES = ["TJ", "JJ"];

function capitalize(word) {
  return word.charAt(0).toUpperCase() + word.slice(1).toLowerCase();
}

// Performer names from a movie slug like DOMINIC7, TJ-BOOKER2 or D-MONEY.
function extract_performers(slug) {
  if (slug.toUpperCase().includes("BUKAKKE")) return [];
  const single = /^([A-Z])-([A-Za-z]+)\d*$/.exec(slug);
  if (single) return [`${single[1]}-${capitalize(single[2])}`];
  const performers = [];
  for (const part of slug.split("-")) {
    const match = /([A-Za-z]+)\d*/.exec(part);
    if (!match) continue;
    const name = match[1];
    performers.push(
      SPECIAL_PERFORMER_NAMES.includes(name.toUpperCase()) ? name.toUpperCase() : capitalize(name),
    );
  }
  return performers;
}

// "'Name 7: Descriptive Part'" from a search result like "DOMINIC7 / BLOWJOB-FEET".
function format_title(search_result, performers, slug) {
  const parts = search_result.split("/");
  const descriptive = parts.length > 1 ? parts[1] : parts[0];
  const description = descriptive
    .split("-")
    .flatMap(part => part.split(/\s+/))
    .filter(Boolean)
    .map(capitalize)
    .join(" ");
  if (!performers.length) return description;
  const cast = performers.length === 1
    ? performers[0]
    : `${performers.slice(0, -1).join(", ")} & ${performers[performers.length - 1]}`;
  if (performers.length === 1) {
    const number = /[A-Za-z]+(\d+)/.exec(slug);
    if (number) return `${cast} ${number[1]}: ${description}`;
  }
  return `${cast}: ${description}`;
}

async function title_from_search(ctx, slug) {
  let page;
  try {
    page = await http(ctx, `${BASE_URL}/dt/classic/ClassicSearch.pl?search=${encodeURIComponent(slug)}`);
  } catch {
    return slug;
  }
  const results = xpath(
    page,
    "//div[contains(@class, 'RecruitBox')]/div[contains(@class, 'RecruitBoxText')]/text()",
  ).map(node => node.text.trim());
  if (!results.length) return slug;
  const exact = results.find(result => result.split("/")[0].trim().toUpperCase() === slug.toUpperCase());
  return format_title(exact || results[0], extract_performers(slug), slug);
}

export async function url(ctx) {
  const source = String(ctx.url || "");
  const page = await http(ctx, source);
  const slugs = xpath(page, '//div[@id="BodyContainer"]//h4/text()')
    .map(node => node.text.trim())
    .filter(Boolean);
  const slug = slugs[0] || "";
  if (!slug) throw new Error("未在此页面找到场景标题");
  const title = await title_from_search(ctx, slug);

  let release = null;
  for (const node of xpath(page, '//div[@class="MovieBlurb"]/div[@class="Right"]/text()')) {
    const match = /\d{4}-\d{2}-\d{2}/.exec(node.text);
    if (match) { release = match[0]; break; }
  }

  const detail = xpath(
    page,
    "//h4[contains(text(), 'HOW IT WENT DOWN')]/following-sibling::p/text()",
  ).map(node => node.text.trim()).filter(Boolean);

  let poster = null;
  const posters = xpath(page, "//video/@poster");
  if (posters.length) poster = absolute(posters[0].text, BASE_URL) || null;

  const performers = extract_performers(slug);
  const extra = {
    media_type: "video",
    catalog_number: null,
    overview: detail.length ? detail.join("\n\n") : null,
    release_date: release,
    poster_path: poster,
    runtime: null,
    genres: [],
    production_companies: [{ id: null, name: STUDIO, logo_path: null, origin_country: null }],
    credits: {
      cast: performers.map((name, order) => ({
        id: null, name, order, character: null, profile_path: null,
      })),
      crew: [{ id: null, name: DIRECTOR, job: "Director", department: null, profile_path: null }],
    },
  };
  return item(source, title, source, extra);
}
