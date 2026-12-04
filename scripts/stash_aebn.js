// SPDX-License-Identifier: AGPL-3.0-only
// Adapted from stashapp/CommunityScrapers scrapers/AEBN/AEBN.yml and
// scrapers/AEBN/AEBN.py.
// Upstream commit: 1564334cf827c97e9d5c0a247823b6eedac444ca.
//   AEBN.yml sha256: c7adb0418327a4d413d4e7dca5661d94c9ba885697a7309e5a684dfd43b3c316
//   AEBN.py  sha256: 915d2065b50d5666d3ea06b686d53248f33cd6093da348c99cdf62ba3940f73c
// Modified: native QuickJS port. The static driver cookie (`ageGated=true`) is
// replayed as a `Cookie` request header. `sceneByURL` maps to `media.url`
// (movie page or an individual `#scene-N`/`#rl_N` section) and the declarative
// `performerByURL` scraper maps to `performer.url`.
// Notes (limitations):
//   - `groupByURL` (declarative movieScraper) is a group resource, which this
//     service does not model, so it is not ported.
//   - The `production_date` sub-fetch (`m.aebn.net/movie/2257/<id>`) has no model
//     field and is not performed; the scene `date` is the release date.
//   - Cast entries carry a performer URL upstream, but the Cast model has no URL
//     field, so only the names are kept; the `scene` group is likewise dropped.
//   - Non-standard performer gender/ethnicity values are sanitised to the model
//     enum or dropped.
import { absolute, clean, http, item, xpath } from "@media/core";

const COOKIE = "ageGated=true";
const GENRES = { "101": "straight", "102": "gay" };
const GENDERS = [
  "male", "female", "transgender_male", "transgender_female",
  "intersex", "non_binary", "unknown",
];
const MONTHS = {
  Jan: 1, Feb: 2, Mar: 3, Apr: 4, May: 5, Jun: 6,
  Jul: 7, Aug: 8, Sep: 9, Oct: 10, Nov: 11, Dec: 12,
};
const MONTHS_FULL = {
  January: 1, February: 2, March: 3, April: 4, May: 5, June: 6,
  July: 7, August: 8, September: 9, October: 10, November: 11, December: 12,
};

export const manifest = {
  id: "stash_aebn", name: "AEBN", version: "1.0.0",
  category: "adult", default_enabled: false,
  domains: [
    "aebn.com", "www.aebn.com", "gay.aebn.com", "straight.aebn.com",
    "mansurfer.tv", "www.mansurfer.tv",
  ],
  capabilities: { media: ["url"], performer: ["url"] },
};

function host_of(url) {
  const match = /^https?:\/\/([^/]+)/i.exec(String(url || ""));
  return match ? match[1].toLowerCase() : "";
}

function is_supported(host) {
  return host === "aebn.com" || host.endsWith(".aebn.com")
    || host === "mansurfer.tv" || host === "www.mansurfer.tv";
}

function pad2(value) {
  return String(value).padStart(2, "0");
}

function first_text(tree, expression) {
  const node = xpath(tree, expression)[0];
  return node ? String(node.text || "").trim() : "";
}

function texts(tree, expression) {
  return xpath(tree, expression)
    .map(node => clean(node.text))
    .filter(Boolean);
}

function opt(value) {
  return value ? value : null;
}

// Mirrors the upstream movie/section URL normalisation (no global URL in QuickJS).
function movie_page_url(url) {
  const text = String(url || "");
  const host = host_of(text);
  const path = (/^https?:\/\/[^/?#]+([^?#]*)/i.exec(text) || [])[1] || "";
  if (host.includes("aebn.com") && path.includes("/movies/")) {
    return text.split("#")[0];
  }
  const movie = /[?&]movieId=(\d+)/.exec(text);
  if (movie) {
    const genre_match = /[?&]genreId=(\d+)/.exec(text);
    const genre = genre_match ? (GENRES[genre_match[1]] || "straight") : "straight";
    return `https://${genre}.aebn.com/${genre}/movies/${movie[1]}`;
  }
  return null;
}

function fragment_of(url) {
  const text = String(url || "");
  const index = text.indexOf("#");
  return index >= 0 ? text.slice(index + 1) : "";
}

function seconds(timestamp) {
  const match = /\d+(?::\d+)+/.exec(String(timestamp || ""));
  if (!match) return null;
  return match[0].split(":").reduce((total, part) => total * 60 + Number(part), 0);
}

function parse_date(value) {
  const text = String(value || "").replace(/Sept/g, "Sep").trim();
  let match = /^([A-Za-z]{3}) (\d{1,2}), (\d{4})$/.exec(text);
  if (match && MONTHS[match[1]]) {
    return `${match[3]}-${pad2(MONTHS[match[1]])}-${pad2(match[2])}`;
  }
  match = /^([A-Za-z]+) (\d{1,2}), (\d{4})$/.exec(text);
  if (match && MONTHS_FULL[match[1]]) {
    return `${match[3]}-${pad2(MONTHS_FULL[match[1]])}-${pad2(match[2])}`;
  }
  return null;
}

function movie_categories(tree) {
  return texts(tree, '//div[contains(@class,"dts-detail-movie-categories-content")]/a');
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

function cast_of(nodes) {
  return nodes
    .map((node, order) => ({
      id: null, name: clean(node.text), character: null, order, profile_path: null,
    }))
    .filter(entry => entry.name);
}

function crew_of(directors) {
  return directors.map(name => ({
    id: null, name, job: "Director", department: null, profile_path: null,
  }));
}

function common_fields(tree) {
  return {
    release_date: parse_date(
      first_text(tree, '//li[@class="section-detail-list-item-release-date"]/text()'),
    ),
    directors: texts(tree, '//li[@class="section-detail-list-item-director"]//a'),
    studio: first_text(tree, '//li[@class="section-detail-list-item-studio"]//a/text()')
      .replace(/,+$/, ""),
  };
}

function studio_company(name) {
  return name
    ? [{ id: null, name, logo_path: null, origin_country: null }]
    : [];
}

function to_movie_scene(tree, canonical) {
  const common = common_fields(tree);
  const title = first_text(tree, '//div[@class="dts-section-page-heading-title"]/h1/text()');
  const details = texts(tree, '//div[@class="dts-section-page-detail-description-body"]')[0] || "";
  const duration = seconds(
    first_text(
      tree,
      '//li[@class="section-detail-list-item-duration"][contains(span,"Running Time")]/text()',
    ),
  );
  const cast = cast_of(
    xpath(tree, '//div[contains(@class,"movie-meta-information")]//a[contains(@class,"dts-movie-star-wrapper")]'),
  );
  const image = first_text(tree, '//img[contains(@class,"dts-modal-boxcover-front")]/@src');
  return item(canonical, title, canonical, {
    media_type: "video",
    release_date: common.release_date,
    overview: details,
    runtime: duration,
    poster_path: image ? absolute(image, canonical) : null,
    genres: to_tags(movie_categories(tree)),
    production_companies: studio_company(common.studio),
    credits: { cast, crew: crew_of(common.directors) },
  });
}

function to_section_scene(tree, section, canonical) {
  const common = common_fields(tree);
  const movie_title = first_text(tree, '//div[@class="dts-section-page-heading-title"]/h1/text()');
  const label = first_text(section, './/span[@class="dts-panel-header-title-no-link"]/text()');
  let title = first_text(section, './/picture[@class="dts-primary-scene-image"]/img/@alt');
  if (!title && movie_title && label) title = `${movie_title}, ${label}`;
  const homepage = `${canonical}#${section.attrs?.id || ""}`;
  const duration = seconds(
    first_text(
      section,
      './/span[contains(@class,"dts-scene-title-metadata")]/span/text()',
    ),
  );
  const cast = cast_of(xpath(section, './/a[contains(@class,"dts-movie-star-wrapper")]'));
  const tag_names = texts(section, './/div[@class="scene-strip-meta-data"]/div/a')
    .concat(movie_categories(tree));
  let image = first_text(section, './/picture[@class="dts-primary-scene-image"]/img/@src');
  if (image) image = absolute(image, canonical).split("?")[0];
  return item(homepage || canonical, title || movie_title, homepage || canonical, {
    media_type: "video",
    release_date: common.release_date,
    runtime: duration,
    poster_path: image || null,
    genres: to_tags(tag_names),
    production_companies: studio_company(common.studio),
    credits: { cast, crew: crew_of(common.directors) },
  });
}

function find_scene(tree, fragment) {
  const sections = xpath(tree, '//section[starts-with(@id, "scene-")]');
  const match = /^(scene-|rl_)(\d+)$/.exec(fragment);
  if (!match) return null;
  if (match[1] === "scene-") {
    return sections.find(section => section.attrs?.id === fragment) || null;
  }
  const index = Number(match[2]) - 1;
  return index >= 0 && index < sections.length ? sections[index] : null;
}

async function fetch_page(ctx, url) {
  const response = await http(ctx, url, {
    include_headers: true,
    allow_not_found: true,
    headers: { Cookie: COOKIE },
  });
  if (!response || response.status !== 200) return null;
  return response.text;
}

async function scene_from_url(ctx, url) {
  const page_url = movie_page_url(url);
  if (!page_url) throw new Error("不是 AEBN 影片 URL");
  const page = await fetch_page(ctx, page_url);
  if (!page) throw new Error("无法获取 AEBN 页面");
  const canonical = first_text(page, '//link[@rel="canonical"]/@href') || page_url;
  const fragment = fragment_of(url);
  if (!fragment) return to_movie_scene(page, canonical);
  const section = find_scene(page, fragment);
  if (!section) return to_movie_scene(page, canonical);
  return to_section_scene(page, section, canonical);
}

function measure_cm(value) {
  const match = /\((\d+)/.exec(String(value || ""));
  return match ? Number(match[1]) : null;
}

function gender_of(raw) {
  const mapped = String(raw || "").trim() === "TS" ? "transgender_female" : String(raw || "").trim();
  if (!mapped) return null;
  const normal = mapped.toLowerCase().replace(/[\s-]+/g, "_");
  return GENDERS.includes(normal) ? normal : null;
}

function ethnicity_of(raw) {
  const value = String(raw || "").trim();
  if (!value) return null;
  return value === "White" ? "Caucasian" : value;
}

function birth_of(raw) {
  const text = String(raw || "");
  const match = /:\s*([^:]+)$/.exec(text);
  return parse_date(match ? match[1] : text);
}

function first_image(tree, base) {
  const raw = xpath(
    tree,
    '//div[contains(@class,"dts-star-detail-avatar")]/picture/img[not(contains(@src,"gender_symbols"))]/@src',
  ).map(node => String(node.text || "").trim()).filter(Boolean)[0];
  if (!raw) return null;
  const value = raw.replace(/^\/\//, "https://").replace(/\?.*$/, "");
  return /^https?:\/\//i.test(value) ? value : absolute(value, base);
}

function performer_from_page(page, source) {
  const name = first_text(page, '//div[contains(@class,"dts-star-name")]/h1');
  if (!name) throw new Error("未找到 AEBN 演员姓名");
  const urls = xpath(
    page,
    '//link[@rel="canonical"]/@href | //section[contains(@class,"dts-star-details")]//a[i[contains(@class,"dts-icon-twitter")]]/@href',
  ).map(node => String(node.text || "").trim()).filter(Boolean);
  return {
    id: urls[0] || source,
    name,
    urls,
    image: first_image(page, source),
    gender: gender_of(first_text(page, '//li[@class="section-detail-list-item-gender"]/text()')),
    birth_date: birth_of(
      first_text(page, '//div[contains(@class,"dts-star-attributes-bio")]//li[contains(.,"Birth Date")]'),
    ),
    ethnicity: ethnicity_of(first_text(page, '//li[@class="section-detail-list-item-ethnicity"]/text()')),
    eye_color: opt(first_text(page, '//li[@class="section-detail-list-item-eye-color"]/text()')),
    hair_color: opt(first_text(page, '//li[@class="section-detail-list-item-hair-color"]/text()')),
    height: measure_cm(first_text(page, '//li[@class="section-detail-list-item-height"]')),
    weight: measure_cm(first_text(page, '//li[@class="section-detail-list-item-weight"]')),
    measurements: null,
    overview: opt(first_text(page, '//div[contains(@class,"dts-star-bio")]')),
    aliases: [],
    death_date: null,
    country: null,
    tattoos: null,
    piercings: null,
  };
}

export async function url(ctx) {
  if (!is_supported(host_of(ctx.url))) throw new Error("不是受支持的站点");
  return scene_from_url(ctx, String(ctx.url || ""));
}

export async function performer_url(ctx) {
  const source = String(ctx.url || "");
  if (!is_supported(host_of(source))) throw new Error("不是受支持的站点");
  const page = await fetch_page(ctx, source);
  if (!page) throw new Error("无法获取 AEBN 演员页");
  return performer_from_page(page, source);
}
