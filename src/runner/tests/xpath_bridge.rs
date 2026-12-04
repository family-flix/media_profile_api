use super::*;

const SOURCE: &str = r#"
import { http, xpath, xpath_text, absolute, item } from "@media/core";
export const manifest = {
  id: "xpath_fixture", name: "XPath Fixture", version: "1.0.0",
  category: "video", domains: ["example.com"], capabilities: { media: ["url"] },
};
export async function url(ctx) {
  const html = await http(ctx, "https://example.com/movie");
  const variables = { item: '//div[@class="item"]' };
  const title = xpath_text(html, '$item/a/div[@class="video-title"]', variables);
  const href = xpath(html, '$item/a[@class="box"]/@href', variables)[0].text;
  const siblings = xpath(html, '//div[@class="other"]/a[@href="/x"]/following-sibling::a');
  if (title !== "First & Title") throw new Error("title mismatch: " + title);
  if (href !== "/v/1") throw new Error("href mismatch: " + href);
  if (siblings.length !== 2) throw new Error("sibling mismatch: " + siblings.length);
  return item("1", title, absolute(href, "https://example.com"), {
    media_type: "movie", overview: siblings.map(node => node.text).join(","),
  });
}
"#;

const HTML: &str = r#"<html><body>
  <div id="content">
    <div class="item">
      <a class="box" href="/v/1"><div class="video-title">First &amp; Title</div></a>
    </div>
    <div class="item">
      <a class="box" href="/v/2"><div class="video-title">Second</div></a>
    </div>
  </div>
  <div class="other"><a href="/x">x</a><a href="/y">y</a><a href="/z">z</a></div>
</body></html>"#;

#[test]
fn xpath_bridge_runs_through_the_quickjs_host() {
    FETCH.with(|mock| {
        *mock.borrow_mut() = Some(Box::new(|url: &str, _| {
            assert_eq!(url, "https://example.com/movie");
            Ok(response(json!(HTML)))
        }))
    });
    let script = Script {
        manifest: inspect(SOURCE, Duration::from_millis(500)).unwrap(),
        source: SOURCE.to_string(),
    };
    let result = run(
        &script,
        "media.url",
        json!({"url":"https://example.com/movie"}),
        Duration::from_secs(2),
    );
    FETCH.with(|mock| *mock.borrow_mut() = None);
    let result = result.unwrap();
    assert_eq!(result["id"], "1");
    assert_eq!(result["title"], "First & Title");
    assert_eq!(result["homepage"], "https://example.com/v/1");
    assert_eq!(result["overview"], "y,z");
}
