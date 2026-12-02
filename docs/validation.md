# 验证记录

日期：2026-12-02。在线记录为 TMDB 字段迁移前的请求结果；字段迁移后通过新增的模型校验与原来源回包测试验证，未重复调用全部上游。本机运行 `cargo run --offline`，默认监听 `127.0.0.1:3201`，未配置站点 Cookie 或浏览器。没有发送视频播放、下载或账号写入请求。

## 离线检查

`cargo test --locked --offline`、`cargo fmt --check`、`cargo clippy --locked --offline --all-targets -- -D warnings`。

模型迁移前的 19 个测试覆盖：全部 16 个模块的元数据与导出、各类搜索/详情回包、优酷匿名令牌刷新、已发布正片目录校验、未上映作品资料、红果不透明分集 ID、成人站点不同链接格式、上游验证失败、JS 死循环和未完成 Promise、域名/IP 限制、脚本鉴权、安装/升级/移除、失败升级保留旧版、外部文件热更新、并发执行区间重叠、部分/全部来源失败。

## 真实 HTTP 调用

普通影视搜索词为 `三体`，成人来源仅对 Eporner 搜索 `interview`。详情使用同一来源搜索返回的 ID，优酷另使用参考库提供的已发布剧集 showId。以下为本次调用结果，不是持续可用性保证。

| 来源 | 搜索 | 详情 |
| --- | --- | --- |
| B站 | 初次返回 7 项；后续重复搜索出现 HTTP 412 | season `26257` 返回资料和 29 集 |
| 爱奇艺 | 新版官网搜索接口返回 19 项 | 专辑 `5111902135312401` 返回资料和 1 集 |
| 优酷 | 返回 1 项本站作品，外站播放结果不归入优酷 | `bcaa87c7834c46f99e7b` 返回 30 集；未上映电影返回资料、空分集及目录警告（新结构为 `warnings`） |
| 腾讯 | 返回 10 项 | 首项未上映作品 `mzc00200gq865do` 返回资料、空分集 |
| 红果 | 返回 10 项 | `7683796062888283160` 返回资料和 3 集 |
| 芒果TV | 上游返回 HTTP 403，已在来源错误中保留 | 未执行在线详情，仅验证离线分集回包 |
| Eporner | 返回 59 项，过滤无影片标识的广告占位 | 首项返回影片元数据与官网链接 |
| 其他 9 个成人来源 | 未执行在线调用 | 仅验证离线卡片与详情回包 |

一次六来源聚合在约 1.4 秒内返回 40 项；当次 B站 412、芒果 403，其余四来源成功，HTTP 200 且保留两个来源错误。所有失败均未伪装为空列表。

可重复调用：

```sh
curl --get 'http://127.0.0.1:3201/search' --data-urlencode 'keyword=三体'
curl --get 'http://127.0.0.1:3201/details' --data-urlencode 'source=youku' --data-urlencode 'id=bcaa87c7834c46f99e7b'
curl --get 'http://127.0.0.1:3201/search' --data-urlencode 'keyword=interview' --data-urlencode 'sources=eporner'
```

没有增加浏览器验证、代理池或自动重试来规避站点限流。需要登录态的部署可通过 `SCRIPT_CONFIG` 提供自己的 Cookie；本次未验证这类凭据。

## TMDB 脚本与配置声明

已新增 TMDB 来源，使用 `.env` 中的密钥，经本机 Rust HTTP 服务实测：

| 调用 | 结果 |
| --- | --- |
| search，keyword=Fight Club，sources=tmdb | 返回 18 项电影/剧集，包含 movie:550，过滤人物 |
| details，source=tmdb，id=movie:550 | 返回《搏击俱乐部》，139 分钟，75 位演员及分类、评分 |
| details，source=tmdb，id=tv:1399 | 返回《权力的游戏》，9 个季对象（含特别季），373 个目录条目，其中常规剧集 73 集，与 number_of_episodes 一致 |

配置声明沿用 FindRSS 的 config_schema 子集；离线测试覆盖默认值、嵌套对象/数组、必填/类型/枚举/范围/格式、配置大小、未知字段、特殊对象原型、错误消息不回显值，以及非法声明升级保留旧版。

最新配置声明改造后，39 项离线测试、cargo fmt --check、Clippy（-D warnings）通过。重新调用 /scripts，17 个来源加载成功，TMDB 的 config_schema 显示 api_key 必填且 writeOnly、language 默认 zh-CN；重新实测 TMDB 搜索和 movie:550 详情成功，检查的三个接口响应均未包含已配置密钥。

## 红果搜索相关性修复

用户测试确认此前红果的 10 项回包混入了关联推荐，不能全部视作关键词命中。已复现：query=三体 的回包包含《降临》等非标题匹配条目，随机不存在的词也会返回内容。红果脚本 1.1.1 改为仅保留当前页标题包含关键词的条目，不通过简介或题材猜测命中。

热更新后真实调用 `/search?keyword=三体&sources=hongguo` 返回 1 项《黑森林求生：只有我解锁三体科技》；`keyword=zzqkfnw839174noresult` 返回空列表，二者均为正常 HTTP 响应。新增回归测试覆盖推荐排除、仅简介相关、去重、关键词/页码传递、无命中及上游拒绝。当前不额外扫描后续页，不能将单页空结果解释为全站绝无匹配。

## 聚合搜索排序与来源权重

未指定来源时，聚合结果按名称完全匹配、前缀匹配、包含关键词、其他排序；同类部分匹配以标题短者优先，再按来源权重降序，同键保留原顺序。权重声明为 manifest.weight，默认 50，TMDB 为 100、红果为 0；指定 sources/source/platform 时保留原顺序。

44 项离线测试、cargo fmt --check、Clippy（-D warnings）通过，新增覆盖电影 title 与剧集 name、中文/大小写/标点、权重默认值、热更新、非法权重升级及显式来源的顺序兼容。

重启后真实请求 `/search?keyword=三体` 返回 41 项，检查全部结果符合排序规则；前三项为 TMDB 的同名剧集/电影，随后为优酷《三体》。`/scripts` 核对七个非成人来源权重正确，健康检查显示 17 个脚本且无加载错误。当次 B站 HTTP 412、芒果 HTTP 403、腾讯搜索回包年份校验失败（invalid year）；这些来源错误保留在 data.sources，其他来源结果正常返回。排序仅覆盖本次各来源返回的当前页。

## 纯 JavaScript 前端

`frontend/` 通过同源 Rust 服务访问，页面沿用原版截图的横排海报、图文详情、圆形演职员头像和分集布局。Model 管理请求与状态，View 使用 DOM 文本和语义节点渲染，没有第三方前端依赖。

45 项 Rust 测试和 10 项 Node.js 前端状态测试通过；格式及 Clippy（-D warnings）检查通过。新增验证覆盖静态资源路由与文件隔离、查询编码、默认聚合和指定来源、成人开关传递、翻页使用已提交条件、取消旧搜索与详情、迟到响应隔离、部分失败及全部失败、分季选择、非 JSON 错误。

Ego 浏览器实测普通影视接口：默认搜索“三体”返回 41 项，点击首个 TMDB 结果取得 14 位演职员和 30 集目录；指定 TMDB 搜索 Fight Club 返回 18 项，电影详情显示 139 分钟和 75 位演职员。390px 手机尺寸检查通过，页面没有横向溢出，详情可以定位显示；主内容所有元素均有 data-n 语义标识。

另外使用浏览器合成回包检查切换常规季/特别篇、详情失败重试、关闭详情恢复海报焦点、空结果、全部来源失败及保留单来源错误；标题中的 HTML 文本不作为标签执行，非法协议的官网与分集链接不会变成可点击链接。合成回包已移除，后续来源选择和翻页均通过真实服务验证。本次未从前端逐站巡检成人来源的线上可用性。

## 搜索无匹配时的 HTTP 404

使用合成无匹配词 `media-profile-probe-20261202` 复现 Eporner、Pornhub 网页搜索 HTTP 404。Eporner 的明确空结果标记为 `#vidresults #error` 中的 “No results”；Pornhub 为 `.video-search-page h1` 中的 “Error Page Not Found”。对照请求不存在的 Pornhub 路径，同样返回 404 和相同标题，但没有搜索页容器，因此不能只按状态码或标题把所有 404 视为空结果。

运行时新增显式 `allow_not_found` 选项，以读取受原有大小与超时限制的 404 回包；默认及其他状态的处理保持严格。两来源脚本升级为 1.1.1，仅在命中各自空结果标记时返回空列表，且在解析推荐卡片之前判定；未识别的 404、验证页和详情 404 继续报错。未采用 Pornhub JSON 搜索接口，因为当次随机无匹配词仍返回 30 条记录，无法据此确认命中。

49 项 Rust 测试、格式与 Clippy（-D warnings）检查通过。重启后通过真实本机 `/search` 同时指定这两个来源，以同一测试词请求，得到 HTTP 200、code=0、returned_results=0，两来源均为 version=1.1.1、count=0、error=null。未执行已知影片关键词的在线检索；有结果的搜索与详情兼容性由合成夹具验证。403、412、验证页及其他站点解析问题不属于本次修复。

## Stash 社区规则的独立适配

检查 Stash 的搜索/URL 刮削流程与 Scene/Group 数据定义后，选取 CommunityScrapers 的 `javdb.yml`、`javdb_zh.yml` 作为本次站点规则来源。固定参考提交与 AGPL-3.0 许可见 THIRD_PARTY_NOTICES.md。新增 `scripts/javdb.js` 在当前 QuickJS 内独立执行，搜索与详情沿用已有接口，运行时无需安装 Stash、Python 或 YAML 解析器。

电影/视频摘要增加 `catalog_number`，详情增加 `production_companies`；导演映射到 credits.crew，演员映射到 credits.cast，分类名称映射到 genres，来源没有提供的 ID/评分/国家信息保持未知。TMDB 详情同步保留公司 ID、Logo 和国家字段。前端支持查看编号、片商和导演，全部节点保留语义标识。

56 项 Rust 测试、10 项前端状态测试及格式、Clippy（-D warnings）检查通过。JavDB 的合成中英文夹具覆盖查询参数/Cookie、去重、搜索 ID 取得详情、时长单位、演员顺序、导演/片商、未知字段、日期错误、外站 URL、canonical 身份不匹配、登录页与验证页。浏览器用合成数据验证新字段显示、390px 无横向溢出及语义节点，完成后已移除合成回包。

重启后 /scripts 加载 18 个来源，无脚本加载错误；JavDB 语言默认 zh，Cookie 标注 writeOnly。真实 TMDB movie:550 详情返回 5 个 production_companies，公司 ID 为字符串。以随机无匹配词检查 JavDB 线上响应时，本机 DNS 将 javdb.com 解析为非公网地址，运行器按现有出站规则拒绝访问，来源返回明确错误；未放宽该限制，未验证登录后的真实 JavDB 详情。其他 Stash 社区站点尚未转换。
