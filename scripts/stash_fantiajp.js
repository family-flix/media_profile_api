// SPDX-License-Identifier: AGPL-3.0-only
// Adapted from stashapp/CommunityScrapers scrapers/FantiaJp/FantiaJp.yml and
// scrapers/FantiaJp/FantiaJp.py.
// Upstream commit: 1564334cf827c97e9d5c0a247823b6eedac444ca.
//   FantiaJp.yml sha256: ecaa3a97f4f9f0536db5d58f3168d2cc0813a6c06797d03dfaea841767b5cfee
//   FantiaJp.py  sha256: 9caec271b917494f841469f54e7d688427c0192b3bd9b703da7b0d941e6ca4f7
// Modified: native QuickJS port. The requests.Session cookie jar is reproduced by
// reading the homepage `set-cookie` headers and replaying them on the API call
// together with the `csrf-token` meta value. Scenes map to `media.url` and posts
// to `gallery.url`.
// Notes (limitations):
//   - The studio parent "Fantia" has no model field and is dropped.
//   - Creator images served from the "/images/fallback/" default are discarded.
//   - The posted_at RFC 1123 timestamp is parsed by a fixed-field regex (no
//     timezone conversion; the calendar date is kept verbatim).
import { absolute, http, item, json, xpath } from "@media/core";

const ORIGIN = "https://fantia.jp";
const HOSTS = ["fantia.jp", "www.fantia.jp"];
const UA =
  "Mozilla/5.0 (Macintosh; Intel Mac OS X 10_15_7) AppleWebKit/537.36 (KHTML, like Gecko) Chrome/125.0.0.0 Safari/537.36";
const MONTHS = {
  Jan: 1, Feb: 2, Mar: 3, Apr: 4, May: 5, Jun: 6,
  Jul: 7, Aug: 8, Sep: 9, Oct: 10, Nov: 11, Dec: 12,
};

export const manifest = {
  id: "stash_fantiajp", name: "FantiaJp", version: "1.0.0",
  category: "adult", default_enabled: false,
  domains: HOSTS,
  capabilities: { media: ["url"], gallery: ["url"] },
};

function host_of(url) {
  const match = /^https?:\/\/([^/]+)/i.exec(String(url || ""));
  return match ? match[1].toLowerCase() : "";
}

function post_id(url) {
  const match = /fantia\.jp\/posts\/(\d+)/.exec(String(url || ""));
  return match ? match[1] : "";
}

// requests.Session persists every Set-Cookie; the API call only sets CSRF /
// XHR headers, so the stored cookie pairs are replayed here.
function cookie_of(response) {
  return (response.headers || [])
    .filter(pair => String(pair[0]).toLowerCase() === "set-cookie")
    .map(pair => String(pair[1]).split(";")[0].trim())
    .filter(Boolean)
    .join("; ");
}

function iso_date(value) {
  const match =
    /^[A-Za-z]{3},\s+(\d{1,2})\s+([A-Za-z]{3})\s+(\d{4})\s+\d{2}:\d{2}:\d{2}\s+[+-]\d{4}$/.exec(
      String(value || "").trim(),
    );
  if (!match) return null;
  const month = MONTHS[match[2]];
  if (!month) return null;
  return `${match[3]}-${String(month).padStart(2, "0")}-${match[1].padStart(2, "0")}`;
}

async function post_data(ctx, id) {
  const home = await http(ctx, `${ORIGIN}/`, {
    include_headers: true,
    allow_not_found: true,
    headers: { "User-Agent": UA },
  });
  if (!home || home.status < 200 || home.status >= 300) return null;
  const csrf = xpath(home.text, "//meta[@name='csrf-token']/@content")[0];
  if (!csrf) throw new Error("未在首页找到 CSRF 令牌");
  const headers = {
    "User-Agent": UA,
    "X-CSRF-Token": String(csrf.text || ""),
    "X-Requested-With": "XMLHttpRequest",
  };
  const cookie = cookie_of(home);
  if (cookie) headers.Cookie = cookie;
  const body = await json(ctx, `${ORIGIN}/api/v1/posts/${id}`, {
    allow_not_found: true,
    headers,
  });
  return body && body.post ? body.post : null;
}

function performer_image(fanclub) {
  const image = fanclub?.user?.image?.large;
  if (!image || String(image).includes("/images/fallback/")) return null;
  return absolute(image, `${ORIGIN}/`);
}

function cast_of(fanclub) {
  return [{
    id: null,
    name: fanclub.creator_name,
    character: null,
    order: 0,
    profile_path: performer_image(fanclub),
  }];
}

function scene_of(post, homepage) {
  const fanclub = post.fanclub;
  return item(homepage, post.title.trim(), homepage, {
    media_type: "video",
    release_date: iso_date(post.posted_at),
    overview: String(post.comment || "").trim(),
    poster_path: absolute(String(post.thumb_micro || "").replace(/micro_/g, ""), `${ORIGIN}/`),
    genres: (post.tags || []).map(tag => ({ id: null, name: tag.name })),
    production_companies: [{
      id: null, name: fanclub.name, logo_path: null, origin_country: null,
    }],
    credits: { cast: cast_of(fanclub), crew: [] },
  });
}

async function resolve(ctx) {
  const host = host_of(ctx.url);
  if (!HOSTS.includes(host)) throw new Error("不是受支持的站点");
  const id = post_id(ctx.url);
  if (!id) throw new Error("未在此 URL 中找到 Fantia 帖子 ID");
  const post = await post_data(ctx, id);
  if (!post) throw new Error("未获取到 Fantia 帖子数据");
  return { post, homepage: `${ORIGIN}/posts/${id}` };
}

export async function url(ctx) {
  const { post, homepage } = await resolve(ctx);
  return scene_of(post, homepage);
}

export async function gallery_url(ctx) {
  const { post, homepage } = await resolve(ctx);
  const scene = scene_of(post, homepage);
  return {
    id: scene.homepage,
    title: scene.title,
    homepage: scene.homepage,
    overview: scene.overview,
    image: scene.poster_path,
    date: scene.release_date,
    rating: null,
    studio: post.fanclub.name,
    tags: (post.tags || []).map(tag => tag.name),
    performer_ids: [],
    performers: cast_of(post.fanclub).map(entry => ({
      id: null, name: entry.name, image: entry.profile_path,
    })),
    warnings: [],
  };
}
