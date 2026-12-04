// SPDX-License-Identifier: AGPL-3.0-only
// Adapted from stashapp/CommunityScrapers scrapers/AuntJudys/AuntJudys.py.
// Upstream commit: 1564334cf827c97e9d5c0a247823b6eedac444ca.
// Upstream sha256: AuntJudys.py ad8a814d3cabffc164c1efb339061a3a063ff378768747e9b29da900c1a7b013,
//                 AuntJudys.yml 499b598bb7d1d5c4fa99ee4edb581e5fbd1ab9bb2f41d3913cc358c0b2e08d77.
// Modified: native QuickJS port using the @media/core XPath bridge.
// Notes (limitations):
//   - Only the scene-by-URL entry point is ported (upstream has no search).
//   - Upstream derives `code` from the model gallery's `data-setid` and the cover from
//     `img@src0_4x`; this is reproduced but capped at 50 pagination hops to bound work.
//     The model-gallery link is resolved against the page origin so the fetch bridge
//     receives an absolute URL (upstream passes the href through unchanged).
//     Any failure during that traversal is swallowed so the scene metadata still returns.
//   - Upstream splits MM/DD/YYYY without zero padding; this port zero-pads to the
//     model's required YYYY-MM-DD form.
import { clean, http, item, xpath } from "@media/core";

const UA = "Mozilla/5.0 (Windows NT 10.0; Win64; x64) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/114.0.0.0 Safari/537.36";
const HOSTS = ["auntjudys.com", "auntjudysxxx.com"];

export const manifest = {
  id: "stash_auntjudys", name: "AuntJudys", version: "1.0.0",
  category: "adult", default_enabled: false,
  domains: HOSTS.flatMap(host => [host, `www.${host}`]),
  capabilities: { media: ["url"] },
};

function host_of(url) {
  const match = /^[A-Za-z][A-Za-z0-9+.-]*:\/\/([^/?#]+)/.exec(String(url));
  return match ? match[1].toLowerCase().replace(/:\d+$/, "").replace(/^www\./, "") : "";
}

function origin_of(url) {
  const match = /^([A-Za-z][A-Za-z0-9+.-]*:\/\/[^/?#]+)/.exec(String(url));
  return match ? match[1] : "";
}

function text_at(nodes, index) {
  const node = index < 0 ? nodes[nodes.length + index] : nodes[index];
  return node ? clean(node.text || "") : "";
}

function parse_scene_date(value) {
  const match = /(\d{1,2})\/(\d{1,2})\/(\d{4})/.exec(clean(value));
  if (!match) return null;
  const month = match[1].padStart(2, "0");
  const day = match[2].padStart(2, "0");
  return `${match[3]}-${month}-${day}`;
}

function absolute(src, origin) {
  const value = String(src || "");
  if (!value) return "";
  if (/^[A-Za-z][A-Za-z0-9+.-]*:/.test(value)) return value;
  return `${origin}${value.startsWith("/") ? "" : "/"}${value}`;
}

async function discover_image(ctx, source, page) {
  const origin = origin_of(source);
  try {
    const model_links = xpath(page, "//p/span[@class='update_models']/a/@href");
    // Upstream fetches the model-gallery href verbatim; the bridge needs an absolute URL.
    let next = model_links.length ? absolute(model_links[0].text, origin) : null;
    let code = null;
    let image = null;
    for (let hop = 0; next && hop < 50; hop++) {
      const model_page = await http(ctx, next, { headers: { "User-Agent": UA } });
      next = null;
      const containers = xpath(model_page, `//div[a[@href='${source}']]`);
      if (containers.length) {
        const container = containers[0];
        code = container.attrs["data-setid"] || null;
        const cover = xpath(container, ".//a/img/@src0_4x")[0];
        if (cover && cover.text) {
          image = absolute(cover.text, origin).replace(/-4x/g, "-full");
        }
      } else {
        const page_nav = xpath(model_page, "//a[@class='pagenav' and span[text()='>']]/@href")[0];
        if (page_nav && page_nav.text) next = `${origin}/tour/${page_nav.text}`;
      }
    }
    return { code, image };
  } catch {
    return { code: null, image: null };
  }
}

export async function url(ctx) {
  const source = String(ctx.url || "");
  if (!HOSTS.includes(host_of(source))) throw new Error("不是受支持的站点");

  const page = await http(ctx, source, { headers: { "User-Agent": UA } });

  const title = text_at(xpath(page, "//span[@class='title_bar_hilite']/text()"), -1);
  const release_date = parse_scene_date(text_at(xpath(page, "//div[contains(@class,'update_date')]/text()"), 0));
  const overview = text_at(xpath(page, "//span[@class='update_description']/text()"), -1);
  const performers = xpath(page, "//p/span[@class='update_models']/a/text()[1]").map(node => clean(node.text));
  const tags = xpath(page, "//span[@class='update_tags']/a/text()").map(node => clean(node.text));
  const studio = source.includes("auntjudys.com") ? "Aunt Judy's" : "Aunt Judy's XXX";

  const { code, image } = await discover_image(ctx, source, page);

  const extra = {
    media_type: "video",
    catalog_number: code,
    overview: overview || null,
    release_date,
    poster_path: image || null,
    genres: tags.filter(Boolean).map(name => ({ id: null, name })),
    production_companies: [{ id: null, name: studio, logo_path: null, origin_country: null }],
    credits: {
      cast: performers.filter(Boolean).map((name, order) => ({
        id: null, name, order, character: null, profile_path: null,
      })),
      crew: [],
    },
  };
  return item(source, title, source, extra);
}
