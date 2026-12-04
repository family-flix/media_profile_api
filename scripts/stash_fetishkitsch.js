// SPDX-License-Identifier: AGPL-3.0-only
// Adapted from stashapp/CommunityScrapers scrapers/FetishKitsch/FetishKitsch.py.
// Upstream commit: 1564334cf827c97e9d5c0a247823b6eedac444ca.
// Modified: native QuickJS port; reads the Next.js `__NEXT_DATA__` payload.
// Note: `production_date` has no field in this service's media model and is dropped.
import { http, item, parse_date } from "@media/core";

export const manifest = {
  id: "stash_fetishkitsch", name: "FetishKitsch", version: "1.0.0",
  category: "adult", domains: ["fetishkitsch.com", "www.fetishkitsch.com"], default_enabled: false,
  capabilities: { media: ["url"] },
};

const UNDERSCORE = /_/g;

function post_to_media(post) {
  const homepage = `https://fetishkitsch.com/post/${post._id}`;
  const extra = {
    media_type: "video",
    catalog_number: post.shootCode == null ? null : String(post.shootCode),
    overview: null,
    release_date: post.publishDate ? parse_date(post.publishDate, "Jan 2, 2006") : null,
    runtime: post.videoLength ? Number(post.videoLength) : null,
    poster_path: post.videoThumbnail || null,
    genres: (post.tags || []).map(tag => ({ id: null, name: String(tag).replace(UNDERSCORE, " ") })),
    production_companies: [{ id: null, name: "FetishKitsch", logo_path: null, origin_country: null }],
    credits: {
      cast: (post.people || []).map((person, order) => ({
        id: null, name: String(person).replace(UNDERSCORE, " "), order, character: null, profile_path: null,
      })),
      crew: [],
    },
  };
  return item(homepage, String(post.title || "").replace(UNDERSCORE, " "), homepage, extra);
}

export async function url(ctx) {
  const page = await http(ctx, String(ctx.url || ""));
  const match = /<script id="__NEXT_DATA__" type="application\/json">([\s\S]+?)<\/script>/.exec(page);
  if (!match) throw new Error("上游页面缺少 __NEXT_DATA__");
  const data = JSON.parse(match[1]);
  const post = data && data.props && data.props.pageProps && data.props.pageProps.post;
  if (!post) throw new Error("上游页面缺少场景数据");
  return post_to_media(post);
}
