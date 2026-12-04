// SPDX-License-Identifier: AGPL-3.0-only
// Adapted from stashapp/CommunityScrapers scrapers/CathysCraving/CathysCraving.py and CathysCraving.yml.
// Upstream commit: 1564334cf827c97e9d5c0a247823b6eedac444ca.
// Upstream sha256: CathysCraving.py d1725e6c19cba897336b74328b776075296d4cbf06ce9460165e9c52c0459261,
//                  CathysCraving.yml 30b50925fc51b02798c697ed837cee072e5035e663810e6f475debd8379496f7.
// Modified: native QuickJS port of the lxml scene page (url) scraper.
// Notes:
//   - Scene pages are members-only; the site Cookie is supplied through the shared
//     cookie config field and injected by `http()`.
//   - The title lives in an `/iframe-<n>.html` page; the release date is only on the
//     linked scene index table.
//   - The model has no binary image pipeline, so the upstream data-URI cover (which
//     itself needs the member cookie) is not embedded and is omitted.
//   - The upstream month-only "When -" date (`%Y-%m`) cannot be represented by the
//     media date model, so it is dropped; only the full "Added -" date is used.
//   - `sceneByQueryFragment` walks `fragment.urls`, which this service's fragment
//     input does not carry, so only `media.url` is provided.
import { absolute, clean, cookie_config_schema, http, item, parse_date, xpath } from "@media/core";

export { cookie_config_schema as config_schema };

const HOSTS = ["cathyscraving.com", "www.cathyscraving.com", "members.cathyscraving.com"];
const STUDIO = "Cathy's Craving";

// Performer pages are named after first names only, identified by face.
const PERFORMER_NAMES = {
  chrism2: "Chris Cock",
  dick: "Dick James",
  dirk: "Dirk Huge",
  donny: "Donny Sins",
  isiah: "Isiah Maxwell",
  jason: "Jason Amalfi",
  john: "John Janiero",
  lawson: "Lawson Jones",
  marlon: "Marlon Tesoro",
  randy: "Randy Rodman",
  randyd: "Randy Denmark",
  ray: "Ray Black",
  rico: "Rico Reyes",
  rion: "Rion King",
  robby: "Robby Apples",
  aja: "Aja Cummings",
  alanna: "Alana Thomas",
  alicia: "Alicia Daniels",
  amanda: "Amanda Ryder",
  cathy: "Cathy Craving",
  chanell: "Chanell Heart",
  darian: "Darians Fire",
  fallon: "Fallon West",
  janey: "Janey Web",
  lily: "Lilly Lixx",
  lilyf: "Lilly Lit",
  mia: "Mia Knight",
};

export const manifest = {
  id: "stash_cathyscraving", name: "CathysCraving", version: "1.0.0",
  category: "adult", default_enabled: false,
  domains: HOSTS,
  capabilities: { media: ["url"] },
};

function host_of(url) {
  const match = /^[A-Za-z][A-Za-z0-9+.-]*:\/\/([^/?#]+)/.exec(String(url));
  return match ? match[1].toLowerCase().replace(/:\d+$/, "") : "";
}

function scene_title(ctx, html, url) {
  const frames = xpath(html, "//iframe/@src").map(row => row.text);
  const src = frames.find(value => /\/iframe-\d+\.html$/.test(value));
  if (!src) return Promise.resolve("");
  return http(ctx, absolute(src, url)).then(frame => {
    const parts = [];
    for (const cls of ["scene", "title"]) {
      const row = xpath(frame, `(//span[contains(@class, '${cls}')])[1]`)[0];
      const value = clean(row && row.text);
      if (value) parts.push(value);
    }
    return parts.join(": ");
  });
}

function release_date(ctx, html, url) {
  const index_href = xpath(html, "//a[contains(text(), 'SCENE INDEX')]/@href")[0];
  if (!index_href) return Promise.resolve(null);
  return http(ctx, absolute(index_href.text, url)).then(index => {
    const table = xpath(index, `(//a[normalize-space()='View Scene' and @href="${url}"]/ancestor::table[1])[1]`)[0];
    if (!table) return null;
    const added = xpath(table, ".//span[contains(., 'Added -')]/b")[0];
    if (!added) return null;
    try {
      return parse_date(clean(added.text), "01-02-2006");
    } catch {
      return null;
    }
  }).catch(() => null);
}

function performers(html) {
  const cast = [];
  for (const link of xpath(html, "//a[contains(@href, '/girls+guys/') and not(contains(@href, '/girls+guys/girls.html'))]")) {
    const text = clean(link.text);
    const match = /\/([a-zA-Z0-9]+)\.html/.exec((link.attrs && link.attrs.href) || "");
    const name = match ? PERFORMER_NAMES[match[1]] || text : text;
    if (name) cast.push({ id: null, name, character: null, order: cast.length, profile_path: null });
  }
  return cast;
}

function tags(html) {
  const out = [];
  for (const link of xpath(html, "//span[contains(@class, 'keywords')]//a[contains(@href, 'categories')]")) {
    const name = clean(link.text);
    if (name) out.push({ id: null, name });
  }
  return out;
}

function scene_from_url(ctx, url) {
  if (!ctx.config || !ctx.config.cookie) return Promise.reject(new Error("需要配置 CathysCraving 站点 Cookie"));
  return http(ctx, url).then(async html => {
    const title = await scene_title(ctx, html, url);
    if (!title) throw new Error("未找到场景标题");
    const code = /^Scene\s+(\d+):/.exec(title);
    const description = xpath(html, "//span[contains(@class, 'description')]")[0];
    return item(code ? code[1] : url, title, url, {
      media_type: "video",
      catalog_number: code ? code[1] : null,
      overview: description ? clean(description.text) : null,
      release_date: await release_date(ctx, html, url),
      genres: tags(html),
      production_companies: [{ id: null, name: STUDIO, logo_path: null, origin_country: null }],
      credits: { cast: performers(html), crew: [] },
    });
  });
}

export async function url(ctx) {
  const source = String(ctx.url || "");
  if (!HOSTS.includes(host_of(source))) throw new Error("不是受支持的站点");
  return scene_from_url(ctx, source);
}
