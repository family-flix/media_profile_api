# Third-party notices

优酷、爱奇艺、腾讯视频、芒果TV 的分集解析器和红果的 JSON 解析逻辑改编自 [ltaoo/findrss-scripts](https://github.com/ltaoo/findrss-scripts) 的 `rss/youku.js`、`rss/iqiyi.js`、`rss/vqq.js`、`rss/mgtv.js`、`rss/hongguo.js`。成人影片脚本的站点信息和卡片选择器参考同仓库 `rss/avmoo.js`、`rss/javbus.js`、`rss/javlibrary.js`、`rss/jabletv.js`、`rss/pornhub.js`、`rss/xvideos.js`、`rss/youporn.js`、`rss/redtube.js`、`rss/tube8.js`、`rss/eporner.js`。

Copyright (c) 2026 ltaoo. 原 MIT 许可全文保留于 [docs/findrss-scripts-LICENSE](docs/findrss-scripts-LICENSE)。这些改编只提取媒体资料和官网播放链接，未引入参考库的浏览器或媒体代理后端。

`src/runtime/config.js` 改编自同作者 [findrss-worker](https://github.com/ltaoo/findrss-worker) 的 `server/lib/script_config.js`（本地参考库携带的运行时副本），沿用其配置 schema 子集、默认值和校验逻辑；适配 QuickJS 的 JSON 克隆、UTF-8 长度计算，并限制普通对象原型。版权与 MIT 许可同上。

Rust runner 的设计参考本地 `findrss/internal/service/script.go` 的每次执行建立独立上下文、受控宿主 HTTP、Promise 结果和执行时限模式；本项目使用 QuickJS 重新实现，未复制 Go 服务代码。Rust 依赖的许可分别见相应 crate。

`scripts/javdb.js` 的站点搜索和详情字段规则改编自 Stash 社区仓库 [stashapp/CommunityScrapers](https://github.com/stashapp/CommunityScrapers)，固定参考提交 `1564334cf827c97e9d5c0a247823b6eedac444ca` 的 [scrapers/javdb.yml](https://github.com/stashapp/CommunityScrapers/blob/1564334cf827c97e9d5c0a247823b6eedac444ca/scrapers/javdb.yml) 和 [scrapers/javdb_zh.yml](https://github.com/stashapp/CommunityScrapers/blob/1564334cf827c97e9d5c0a247823b6eedac444ca/scrapers/javdb_zh.yml)。版权归上游贡献者。该改编脚本依 AGPL-3.0 发布，许可全文保留于 [docs/community-scrapers-AGPL-3.0.txt](docs/community-scrapers-AGPL-3.0.txt)，修改记录位于脚本头部；其许可与上面的 MIT 改编代码分别列明。

详情适配流程参考 [stashapp/stash](https://github.com/stashapp/stash) 提交 `c8569ebf89451036611b55d67a7ff6fc4720b4e5` 的 `pkg/scraper/definition.go` 以及 `graphql/schema/types/scraper.graphql`、`scraped-group.graphql` 所描述的搜索/URL 刮削与 Scene/Group 元数据。当前实现通过本项目的 QuickJS 与 CSS 选择器执行，Stash、Python、YAML 解释器均不属于运行依赖。
