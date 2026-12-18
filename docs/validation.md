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

## 阶段 1：能力声明、URL/片段入口与来源预算

manifest 新增可选 `capabilities`（资源类型 → 操作列表）与 `default_enabled`。旧脚本未声明时按 `media: ["search", "details"]` 处理，`/scripts` 会显示解析后的默认能力。声明了未支持资源、未知操作、空列表或重复操作会在加载/安装时失败；声明的每项能力都必须有对应导出函数。

新增 `GET /details/url` 执行 `media.url`，仅接受来源声明域名上的 HTTPS 绝对 URL；新增 `POST /fragment` 执行 `media.fragment`，接收标题、编号、文件名或指纹中的至少一项。未声明能力的来源调用返回 400；运行器只允许 media 资源执行，其余资源在模型落地前返回明确 unsupported 错误。JavDB 升级到 1.1.0，声明并可执行 `media.url`。

未指定来源的聚合搜索只包含 `default_enabled` 且声明 `media.search` 的来源；显式 `sources` 不受 `default_enabled` 限制。`SEARCH_MAX_SOURCES`（默认 100）限制聚合搜索的来源数，超过时返回 503 并提示显式选择来源。

61 项 Rust 测试、`cargo fmt --check`、Clippy（-D warnings）通过。新增测试覆盖：URL-only 来源不进入聚合搜索且拒绝 search/details、声明域名与 HTTPS 校验、片段输入与能力校验、`default_enabled:false` 的聚合排除与显式调用、来源预算、能力声明校验与旧来源默认值。未新增浏览器验证；非媒体资源的模型、接口和前端入口仍待阶段 5。

## 阶段 2：声明式规则转换工具与首批规则

新增构建期工具 `tools/stash_convert.rb`，把 CommunityScrapers 的 `scrapeJson` 规则子集转换为原生 JS。生成脚本只依赖 `@media/core`，运行阶段不引入 Stash、Python、PowerShell 或 YAML 解析器。转换器支持 `sceneByURL`/`sceneByFragment`、单个共享 JSON scraper、`Title`/`Details`/`Date`/`Image`/`Code`/`URL`/`URLs`/`Performers`/`Tags`/`Studio` 字段，以及 `selector`/`fixed`/`concat`/`split` 与 `replace`/`parseDate` 后处理；无法等价转换的语义（`scrapeXPath`、`subScraper`、未知 GJSON 查询或修饰符、未知字段/后处理）会中止转换并报告，不生成占位脚本。

首批生成 `scripts/stash_10musume.js`、`scripts/stash_1pondo.js`：均来自 CommunityScrapers 固定提交，仅声明 `media.url`、`media.fragment`，`default_enabled: false`，因此不进入默认聚合搜索但可通过显式 `sources` 或 `/details/url`、`/fragment` 调用。核心运行时补充 GJSON 子集（多路 `[a,b]`、数组下标、`#` 长度）、`strings`、`replace` 与 `parse_date`（`2006-01-02`、`January 2, 2006`、`2 January 2006` 布局），不支持的查询/布局抛错而非返回空。

64 项 Rust 测试、10 项前端状态测试、`cargo fmt --check`、Clippy（-D warnings）通过。新增测试覆盖：两种来源的 URL 与文件名两种入口生成相同 JSON 字段、英文/多字段拼接拆分、日期格式、图片前缀修正、编号与片商映射、未知 Code 保持 null、外来 URL 与缺少标题/日期无法解析时报错。未做虚拟控制台外的浏览器验证，也未对两个成人站点发起真实请求。`scrapeXPath`、`subScraper`、`map` 与单位换算仍待后续批次。

## 受控 XPath 宿主能力

`scrapeXPath` 占 CommunityScrapers 规则的大多数，因此新增 `src/xpath.rs` 在解析后的 HTML 树上执行受控 XPath 1.0 子集，并通过 `__xpath` 宿主桥接暴露为 `@media/core` 的 `xpath`、`xpath_text`。实现覆盖 child/descendant/descendant-or-self/self/parent/ancestor/ancestor-or-self/following-sibling/preceding-sibling/following/preceding/attribute 轴，`name`/`*`/`text()`/`node()`/`comment()` 节点测试，位置与布尔谓词，`$变量`（用于 Stash `common` 选择器），以及 `contains`/`starts-with`/`ends-with`/`substring*`/`translate`/`normalize-space`/`concat`/`count`/`last`/`position`/`number`/`string`/`string-length` 等函数。表达式长度、步数、结果节点数和文档节点数都设上限；未支持的轴、函数、GJSON 式查询或语法抛出说明性错误，不返回空结果。

`src/xpath.rs` 新增 9 项单元测试，另加 1 项经 QuickJS 宿主执行的集成测试（`src/runner/tests/xpath_bridge.rs`）：覆盖后代谓词、`$变量` 后接路径、属性记录、`following-sibling` 轴、`[n]`/`[last()]` 位置谓词、`text()=` 谓词、联合集排序、`count`/`starts-with`/`normalize-space`/`contains` 标量，以及未知函数、未知轴、截断表达式和空表达式的报错。74 项 Rust 测试、10 项前端状态测试、`cargo fmt --check`、Clippy（-D warnings）通过。后续批次已将 `scrapeXPath` 映射到该能力（见下节）。

## 阶段 2：首批 scrapeXPath 规则

转换器在 `scrapeXPath` 能力与宿主桥接就绪后接入 `sceneByURL` 映射：读取 `xPathScrapers.<name>.common` 的 `$变量` 选择器与 `scene` 字段，`queryURL` 缺省按 `{url}` 处理，`queryURLReplace` 改写查询参数。生成脚本通过 `@media/core` 的 `xpath`/`xpath_text` 在运行时 HTML 上求值，非 `sceneByURL` 动作仍中止转换。

首批生成 6 个 url 规则：`stash_strapon_dreamer`、`stash_thefullenglish`、`stash_harmonyvision`、`stash_kinkyfamily`、`stash_watchmygf`、`stash_boundhoneys`。均来自 CommunityScrapers 固定提交，声明 `media.url` 且 `default_enabled: false`，不进入默认聚合搜索。各脚本头部记录上游路径、提交与 YAML sha256；对应的 `docs/stash-community-inventory.json` 条目补充 `implementation` 字段。

6 个合成 HTML 夹具覆盖标题、简介拼接、属性取图、`style` 正则、`script` 文本正则、`common` 变量下的 `$middle//` 标签/演员/规范 URL、前导空格类名、固定片商等语义。`src/runner/tests/stash_xpath.rs` 另验证外来 URL 在触达上游前被拒、缺少标题时抛错。

81 项 Rust 测试、10 项前端状态测试、`cargo fmt --check`、Clippy（-D warnings）通过。未对这 6 个站点发起真实请求；`scrapeXPath` 的 `sceneByFragment`、`subScraper`、`map`、单位换算及演员/图库/图片资源仍待后续批次。

## 阶段 2：scrapeXPath 批量转换

在首批 6 个规则验证通过后，按当前转换器与 XPath 宿主能力筛选上游：只纳入单一 `scrapeXPath` scraper、仅 `sceneByURL`、仅 `common`/`scene` 键、字段限于 `Title`/`Details`/`Date`/`Image`/`Performers`/`Tags`/`Studio`/`Code`/`URL`/`URLs`、后处理仅 `replace`/`parseDate` 的规则。共 194 份定义满足条件并全部转换成功，加上既有来源后 `scripts/` 共 214 个模块（`/scripts` 计数），其中 207 个声明 `category: adult`。生成脚本均 `default_enabled: false`、仅声明 `media.url`，不进入默认聚合搜索。`docs/stash-community-inventory.json` 为这批 194 份规则补写 `implementation`，`ported_rule_files` 与 `ported_js_scripts` 同步更新。

批量校验暴露并修正两点：

- `common` 变量是文本替换而非独立文档查询。上游存在 `//div[...]/$value` 这类把 `following-sibling::div[...]` 拼接为位置步的写法；`xpath::evaluate` 现在先按变量名做有界替换再解析，并新增相对片段单元测试。绝对变量（`$item/a/...`）仍等价。
- 少数 `url` 片段是完整 `https://` 地址或以 `./` 开头的域名；转换器改为对完整地址取主机、对其它片段去除前导 `.`/`/` 后取首段，避免生成空域名或 `https:`。

新增 `src/runner/tests/stash_batch.rs` 对每个生成的 `scrapeXPath` 脚本做通用校验：解析 `const FIELDS`/`const VARIABLES`，用 `xpath::evaluate` 在空文档上逐条求值所有选择器（覆盖语法与不支持的轴/函数，失败即中止）；并以 mock fetch 传入外来 URL 或空 HTML，要求脚本在触达上游前拒绝或因缺少标题报错。逐站正向字段仍由首批 6 个合成夹具与代表性规则覆盖，其余 188 个来源本批次只做静态表达式与通用运行期校验，未发起真实请求，逐站正向夹具留待后续批次或阶段 6 验收。

84 项 Rust 测试、10 项前端状态测试、`cargo fmt --check`、Clippy（-D warnings）通过。`scrapeXPath` 的 `sceneByFragment`、`subScraper`、`map`、单位换算，以及演员/图库/图片资源仍未转换，涉及这些语义的规则在筛选阶段被排除。

## 阶段 2：scrapeXPath 第二批（Director、map 与日期布局）

在通用校验基础上扩展转换器与运行时，处理剩余可声明式迁移的语义：

- 字段新增 `Director`（写入 `credits.crew`，job 为 `Director`）与 `ProductionDate`（作为 `Date` 的备用来源）。
- 后处理新增 `map`：对单值或列表逐项按键映射，未命中的值保持原样。
- `parse_date` 改为通用 Go 布局解析：覆盖本轮规则实际使用的 35 种布局，包括 `01/02/2006`、`2006-Jan-02`、`January _2, 2006`、`2006年1月2日`、ISO 时间戳、带时区偏移及 `unix`；缺少年/月/日时抛错。新增 `src/runtime/core.test.mjs` 的 35 个布局用例与拒绝用例，`npm run test:frontend` 一并运行。
- YAML 解析允许 `Time`/`Symbol` 受控类型；`url` 片段域名归一化处理前导 `.`/`/`。

按新能力重新筛选可转换规则，新增 38 个来源，合计 232 个 `scrapeXPath` 脚本；`scripts/` 共 252 个模块，其中 245 个成人分类。新增 `stash_frankfurtsexstories` 合成夹具，覆盖 `map` 标签映射、`Director` 写入 crew、日期 `replace` 与 `Studio`。

排除 `TheBattleForEarth.yml`：其日期选择器 `//span[...]text()` 在 XPath 1.0 中缺少 `/`，属于上游无效表达式；宿主按约定报错而非猜测改写，该规则不生成脚本。`src/runner/tests/stash_batch.rs` 现在汇总全部选择器错误后一次性报告，避免只暴露首个失败。

85 项 Rust 测试、46 项 Node.js 测试（10 前端 + 36 日期）、`cargo fmt --check`、Clippy（-D warnings）通过。`javascript`、`subScraper`、`subtractDays` 后处理、多 scraper 规则、`sceneByFragment` 及演员/图库/图片资源仍未转换。

## 阶段 2：scrapeXPath 第三批（片段查询）

转换器接入 `sceneByFragment`：`queryURL` 模板缺省为 `{filename}`，并支持 `{title}`/`{filename}` 等占位符；`queryURLReplace` 按片段规则改写输入值。生成脚本同时导出 `url` 与 `fragment` 入口，片段操作从 `filename`/`title`/`catalog_number`/`fingerprint` 推导查询键，静态 `accept` 校验只对 `url` 生效。`fragment` 操作不再于转换期中止。

按新能力重新筛选，新增 27 个片段来源，`scrapeXPath` 脚本增至 259 个；`scripts/` 共 279 个模块，其中 272 个成人分类。新增 `stash_dlsite` 夹具：`sceneByFragment` 用标题 `RJ123456` 构造 `https://www.dlsite.com/maniax/work/=/product_id/RJ123456.html`，并覆盖 Go 日期布局 `2006年1月2日`、日文标签 `販売日`/`ジャンル`/`声優`、`Details` 段落拼接、canonical URL 与片商。

`following-sibling` 语义经 DLsite 夹具确认：每个 `dt`/`dd` 对独立容器时只取相邻 `dd`；同层扁平的 `<dl>` 中后续 `dd` 均为兄弟节点，引擎按 XPath 1.0 返回全部，不做静默截断。

87 项 Rust 测试、46 项 Node.js 测试、`cargo fmt --check`、Clippy（-D warnings）通过。`javascript`/`subScraper`/`subtractDays` 后处理、单位换算、多 scraper 规则及演员/图库/图片资源仍未转换，筛选阶段排除。

## 阶段 2：多 scraper 分派与 subtractDays

转换器不再要求单一 `scraper`：同一操作出现多条 `sceneByURL`/`sceneByFragment`，或条目引用不同 `scraper` 时，生成分派模板。

- `const SCENES` 记录每个 scraper 的 `action`、`common` 变量与字段；`const OPERATIONS` 记录每个操作的分支数组，分支带 `scraper`、`queryURL` 模板、`queryURLReplace` 与 `accept`。
- URL 操作取首个 `accept` 片段命中的分支（无 `accept` 的分支为兜底）；片段操作取首个命中或首分支。混合 `scrapeXPath`/`scrapeJson` 场景按各自 `action` 选择 `read_xpath`/`read_json` 与 `http`/`json` 请求。
- ID 现取 `code || 改写后的查询键 || 原始键`：`queryURLReplace` 把 URL/文件名规整成作品编号（如 1Pondo 的 `401234_001`）时，`id` 使用该编号而非原始 URL。
- 字段后处理新增 `subtractDays`：`core.js` 的 `subtract_days` 把值解释为天数，从今天（UTC）回推为 `YYYY-MM-DD`。
- 域名归一化修正：去除片段前缀 `.`/`/` 后再剥离 `http(s)://` 取主机；`queryURL` 允许无尾斜杠的 HTTPS 地址。

按新能力重新生成，Stash 社区来源增至 300 份：`scrapeXPath` 279 份（其中 20 份多 scraper 分派）、`scrapeJson` 21 份；2 份使用 `subtractDays`。`scripts/` 共 318 个模块，311 个成人分类。新增 `stash_nebulacms` 夹具：`twotgirls.com` 与 `tgirlplaytime.com` 两个 URL 分派到不同 scraper，验证固定片商字段与日期差异；`src/runtime/core.test.mjs` 新增 `subtract_days` 正反向用例。`stash_batch.rs` 同时解析 `SCENES`（仅校验 `scrapeXPath` 场景）与旧的 `FIELDS`/`VARIABLES` 结构。

88 项 Rust 测试、48 项 Node.js 测试、`cargo fmt --check`、Clippy（-D warnings）通过。`javascript`/`subScraper` 后处理、单位换算，以及 `Groups`/图库/图片资源仍未转换，筛选阶段排除。

## 阶段 2：subScraper 与 javascript 后处理

转换器的 `SUPPORTED_POST` 增加 `javascript` 与 `subScraper`，读取器改为异步，使字段后处理可以在链中再次请求上游：

- `javascript` 代码片段在生成时收集为 `JS_STEPS` 函数数组，字段后处理记为 `{ "js": <index> }`；`apply_steps` 依次调用，片段含 `console.` 时注入空实现的本地 `console`，避免污染宿主。片段只处理宿主传入的字符串，不暴露额外能力。
- `subScraper` 记为嵌套字段规格 `{ "subScraper": { "selector": ..., "post": [...] } }`。`subscrape` 把上一步的值规整为 `https://` 目标，经 `parse.load`（XPath 为 `http`，JSON 为 `json`）取回文档，用同一组 `common` 变量执行 `parse.query`，再递归跑嵌套 `post`。请求仍走既有 `checked_url` 域名与 HTTPS 校验，失败或空结果返回空字符串。
- `apply_steps`/`subscrape`/`read_xpath`/`read_json` 均为异步，字段读取统一 `await`；标量选择器仍按位置展开，数组值逐项串联后处理。
- `replace_hosts`：扫描字段 `post` 中 `replace` 重写出的静态 HTTPS/HTTP 目标（含嵌套 `subScraper`），把仅由真实主机名构成的目标加入 `manifest.domains`，使 `subScraper` 的二次请求能通过域名白名单。含 `$1` 或 `{...}` 占位的目标被 `normalize_domain` 过滤。

按新能力重新筛选并生成，Stash 社区来源增至 386 份：`scrapeXPath` 362 份（21 份多 scraper 分派，7 份使用 `subScraper`，38 份含 `javascript` 片段；混合 `scrapeXPath+scrapeJson` 3 份）、`scrapeJson` 24 份。本批新增 86 份（83 份 xpath、3 份 json），`scripts/` 共 404 个模块，397 个成人分类。`docs/stash-community-inventory.json` 为新增规则补写 `implementation`，`ported_rule_files`/`ported_js_scripts` 同步为 388/387。

新增两个合成夹具：`stash_firstanalquest` 把标题改写成 `http://www.firstanalquest.com/search/?q=...` 后经 `subScraper` 取回搜索页的 `span.thumb-added` 日期，再 `parseDate`，验证跨主机二次请求、`http`→`https` 规整与域名白名单补充；`stash_sheer` 由内联 `javascript` 片段把相对/绝对日期归一后 `parseDate`，验证 `JS_STEPS` 接线。`src/runner/tests/stash_batch.rs` 的静态检查现在递归进入 `post[].subScraper` 选择器，仍以空文档求值全部表达式。

其余含 `#(`/`#.`/`*`/`|`/`@flatten`/`@reverse` 等 GJSON 子集不支持的 JSON 规则，以及 1 份上游无效 XPath（`TheBattleForEarth.yml`）继续在筛选阶段排除，未生成占位脚本。

90 项 Rust 测试、48 项 Node.js 测试、`cargo fmt --check`、Clippy（-D warnings）通过。未新增真实上游请求；单位换算与 `Groups`/演员/图库/图片资源仍待后续批次。

## 阶段 2：补齐多 scraper XPath 规则

重新对照清单后发现 27 份此前未生成、但当前转换器与宿主能力已完全支持的规则（26 份 XPath、1 份 JSON），以多 scraper 分派为主；上游 `TheBattleForEarth.yml` 仍因无效 XPath 排除。

- 逐份生成 `scripts/stash_*.js`，Stash 社区来源由 386 增至 413 份：`scrapeXPath` 388 份（48 份多 scraper 分派、15 份 `subScraper`、45 份 `javascript`；混合 `scrapeXPath+scrapeJson` 3 份）、纯 `scrapeJson` 25 份。
- `scripts/` 共 431 个模块，424 个成人分类；`all_bundled_modules_compile_and_validate` 的计数同步更新。
- `docs/stash-community-inventory.json` 补写 27 项 `implementation`，`ported_rule_files`/`ported_js_scripts` 更新为 415/414。
- 未新增逐站夹具；`stash_batch.rs` 对新增脚本统一校验 XPath 选择器求值（含嵌套 `subScraper`）、外来 URL/片段与空文档，全部通过。
- 其余约 26 份 JSON 规则依赖 `#(...)`/`#.`/`@flatten`/`@reverse`/`@tostr`/`@values`、过滤器管道与对象构造等 GJSON 语义，暂不转换，登记为下一批 GJSON 子集扩展任务。

90 项 Rust 测试、48 项 Node.js 测试、`cargo fmt --check`、Clippy（-D warnings）通过。未发起真实上游请求。

## 阶段 2：扩展 GJSON 子集

为转换此前被筛除的 26 份声明式 JSON 规则，扩展 `src/runtime/core.js` 的 `gjson`：

- 支持 `#(cond)`（首个匹配）与 `#(cond)#`（全部匹配）、`#` 数组长度与 `#.field` 投影、`{key:path}` 对象构造与 `{a,clips.#.title}` 简写（键取路径末段）、多路 `[a,b]`、`|` 过滤器管道，以及 `@flatten`/`@reverse`/`@values`/`@tostr` 修饰符与 `==`/`!=`/`<`/`>`/`<=`/`>=` 条件（含元素级 `#(!=null)#`）。条件与管道切分均尊重引号与括号嵌套，属性名可含 `:`（如 `wp:term`）。
- 对象结果按 Stash 语义序列化为 JSON 文本，供 `javascript` 后处理 `JSON.parse`；数组保持为数组，交由 `strings`/`scalar` 展开。未知修饰符仍抛错。
- 转换器读取 `jsonScrapers.<name>.common` 的 `$变量` 并在生成时递归展开（如 `$terms` → `0._embedded.wp:term|@flatten`、`$contents.scene_name`），`queryURLReplace` 重写出的绝对 HTTPS 目标主机补入 `manifest.domains`。
- 修复 `parseDate` 布局字面量：YAML 会把裸 `2006-01-02T15:04:05` 解析为时间戳并改写分隔符/时区，转换器现在在解析前引用这些标量；据此重新生成全部 439 份 `scripts/stash_*.js`，消除 9 份脚本中错误的日期布局。

逐份生成新增 26 份 JSON 规则（23 份纯 JSON、3 份混合 `scrapeXPath+scrapeJson`）：

- Stash 社区来源由 413 增至 439 份：`scrapeXPath` 391 份（385 份纯 XPath、6 份混合）、纯 `scrapeJson` 48 份；全部脚本中多 scraper 分派 54 份、`subScraper` 18 份、`javascript` 57 份。
- `scripts/` 共 457 个模块，450 个成人分类；`all_bundled_modules_compile_and_validate` 计数同步为 457/450。
- `docs/stash-community-inventory.json` 补写 26 项 `implementation`，`ported_rule_files`/`ported_js_scripts` 更新为 441/440。
- 新增逐站夹具：`stash_pornbox`（`#(...)`/`#.field`/`@flatten` 与多路路径、`Date` 内联 `javascript`）与 `stash_bondagekitties`（`$terms` 展开、`#(cond)#` 过滤、`parseDate` 保留字面布局）。`core.test.mjs` 新增 6 项 GJSON 用例。

92 项 Rust 测试、54 项 Node.js 测试、`cargo fmt --check`、Clippy（-D warnings）通过。未发起真实上游请求。

## 阶段 3：命令式脚本依赖审计与基础助手

阶段 3 迁移仍使用 `script` 动作的规则。先建立入口到共享模块的依赖关系（计划 §4.2）：

- 新增 [stash-script-audit.md](stash-script-audit.md)，把仍未适配的 158 份 script 规则按共享库归并：AyloAPI 35、Altwolia 34、独立/小簇 73、需 cloudscraper/curl_cffi/FlareSolverr 等特殊驱动的 16；逐规则记录解释器入口、`methods`、以及 token/graphql/algolia/session 等宿主能力。审计指出 AyloAPI/Altwolia 规则的**完整**迁移（含 performer/gallery/group/search）依赖阶段 5 的非影视模型与接口，特殊驱动批次依赖阶段 4。
- 在 `src/runtime/core.js` 补充 py_common 兼容助手：`dig`（含“按序取首个存在”的数组键回退）、`replace_all`、`replace_at`、`slugify`（kebab，含去重音与去撇号）。这些是后续逐规则把 Python 逻辑改写为 JS 的共用基础。
- `core.test.mjs` 新增 4 项用例（dig 回退与负索引、replace_all/replace_at 不改动入参且仅命中目标路径、slugify 大小写/撇号/重音/空白）。

92 项 Rust 测试、58 项 Node.js 测试（10 前端 + 48 日期/GJSON/助手）、`cargo fmt --check`、Clippy（-D warnings）通过。未发起真实上游请求；共享客户端与逐规则重写待后续批次。

## 阶段 5：演员、图库、图片模型与接口

- `src/models.rs` 新增 `PerformerSummary`/`PerformerDetails`、`GallerySummary`/`GalleryDetails`、`ImageSummary`/`ImageDetails` 与 `PerformerLink`，并新增 `normalize_resource(resource, operation, output, manifest)`：`media` 沿用摘要/详情拆分，`performer` 搜索校验摘要数组、其余入口校验详情，`gallery`/`image` 仅接受详情类操作。
- 校验覆盖：`source` 注入、成人来源强制 `adult`，`id`/`name` 必填，URL/图片/日期/评分规则复用媒体校验；演员 `gender` 归一为受控枚举，`height`/`weight` 为非负上限内的整数；图库/图片保留 `performer_ids` 关联，详情可带内联 `performers`（至少提供 id 或 name）；图片保留 `catalog_number`。
- `src/runner.rs::run` 去掉“仅 media”限制，改为按资源类型调用 `normalize_resource`；`registry` 既有的能力声明与导出校验无需改动。
- `src/api.rs` 新增 `/performer/search|details|details/url|fragment`、`/gallery/details|details/url|fragment`、`/image/details|details/url|fragment` 及 `/api/v1` 别名；媒体路由抽取为带资源参数的共享实现，行为不变。
- 新增模型测试（演员归一/非法字段、图库/图片关联与访问状态、拒绝搜索）与接口测试（四类资源路由、成人过滤、显式来源的能力不匹配返回 400）。

95 项 Rust 测试、58 项 Node.js 测试、`cargo fmt --check`、Clippy（-D warnings）通过。未发起真实上游请求；前端演员/图库/图片入口待本阶段后续批次。

### 前端入口

- `frontend/model.mjs` 增加 `RESOURCES`/`SEARCHABLE` 与 `parseResource`，草稿新增 `resource`（可由 `?resource=performer|gallery|image` 初始化）；`setResource` 中止在途请求并重置搜索/查询/详情状态。`search` 仅对 `media`/`performer` 生效，`performer` 走 `/performer/search`；`openDetails` 按资源选择 `/details` 或 `/<resource>/details` 并在详情状态记录 `resource`。
- 新增 `lookup({source,url,title,catalog_number,filename,fingerprint})`：有链接时经 `/<resource>/details/url`（GET）；否则至少一项片段信息经 `/<resource>/fragment`（POST JSON）。校验来源、HTTPS（拒绝用户名/密码）与片段长度，仅在 `gallery`/`image` 生效，结果写入以资源标记的详情。
- `frontend/index.html` 新增资料类型切换 `#resource-tabs`（影视/演员/图库/图片）与隐藏的 `#lookup-form`（来源下拉、链接、标题/编号/文件名/指纹、错误位）；保留全部既有 `id`/`data-n`，含 `search-form`，静态资源测试仍通过。
- `frontend/view.mjs` 增加资料类型标签、`posterOf`/`resourceLabel` 适配；切换时切换搜索表单与查询表单、更新标题/简介/占位并重建来源下拉（仅列出具备 `url` 或 `fragment` 的来源）。搜索卡片与详情支持演员/图库/图片：详情展示性别/生卒/身高体重/别名/外链（演员）、标签/内联演员/主页（图库、图片）与访问状态、`catalog_number`、`warnings`。
- `frontend/style.css` 增加资料类型切换、查询表单与详情标签/外链样式，并补齐窄屏布局。

62 项 Node.js 测试（新增演员端点与 `resource` 参数、图库 URL 查询、图片片段 POST、查询校验）、95 项 Rust 测试、`cargo fmt --check`、Clippy（-D warnings）通过。未发起真实上游请求。

## 阶段 3-A：AyloAPI 共享客户端（35 规则）

上游 35 份 AyloAPI 站点规则共用 `scrapers/AyloAPI/scrape.py`；本批把它实现为 `@media/core` 的共享 `aylo` 客户端，再由构建工具 `tools/stash_aylo.mjs` 为每个站点生成 `scripts/stash_*.js`。

- 客户端：先请求 `https://www.<label>.com`，从 `set-cookie` 的 `instance_token` 或页面 `"jwt":"eyJ..."` 取得实例令牌，再带 `Instance`/`User-Agent`/`Origin`/`Referer` 头查询 `https://site-api.project1service.com`；场景 `/v2/releases/{id}`（trailer 走 `parent`）、演员 `/v1/actors/{id}`、搜索 `/v2/releases?...&type=scene` 与 `/v1/actors?...`、片段按标题/文件名/编号相似度（按共享 LCS 比率的 `dig`-兼容实现）。`aylo_site` 改用宿主 `__url`（`absolute`）+ 正则解析主机，因为 QuickJS 没有全局 `URL`。
- 站点差异（片商标号、域名替换、路径改写、`I Know That Girl`/`Sex Selector` 等专属域名、SeanCody/Twistys 等过滤与次级片商）通过每个脚本的 `CONFIG` 函数注入，与各 `.py` 的 `postprocess` 逐一对齐。
- 生成 35 个 `stash_*.js`，能力依上游实际入口：`media: search/fragment/url`，`gallery: url` 或 `url/fragment`（无图库的站点省略），`performer: search/fragment/url`（BlackMaleMe、Killergram 无演员入口）。全部 `default_enabled: false`。
- `docs/stash-community-inventory.json` 为 35 份 `.yml` 补写 `implementation`，`ported_rule_files`/`ported_js_scripts` 更新为 476/475；`all_bundled_modules_compile_and_validate` 计数同步为 492/485（`scripts/` 共 492 个模块，成人分类 485）。
- 新增逐站夹具 `src/runner/tests/stash_aylo.rs`：Babes 的 `media.url`（令牌发现、头、字段映射、性别化标签、`/m=` 图片去缩放）与 `media.fragment`（标题相似度），Brazzers 的 `media.url`（`/scene/`→`/video/`、`JugFuckers`→`Jug Fuckers`），Mofos 的 `gallery.url`（`I Know That Girl`→独立域名）。

已知限制（脚本头部与计划 §4.3 同步记录，不伪装为成功）：

- group（影片/剧集）在本项目没有模型与接口，`groupByURL` 不迁移。
- BangBros `/video`、GayWire `/h1/video`、LetsDoeIt `/watch/`、MyPervyFamily/TouchMyWife `/en/video/` 依赖 HEAD 跟随重定向规范旧链接；运行器不暴露重定向后的最终 URL，无法等价实现。相关 URL 仍含目标 ID，按 ID 查询主流程不受影响。
- Aylo 上游没有“按 ID 详情”操作，这些脚本不声明 `media.details`。

99 项 Rust 测试、62 项 Node.js 测试、`cargo fmt --check`、Clippy（`-D warnings`）通过。未对该批站点发起真实上游请求。

## 阶段 3-B：Altwolia 共享客户端（34 规则）

上游 34 份 Altwolia 站点规则共用 `scrapers/Altwolia/scrape.py`（以及 `VirtualRealPorn` 网络的 `vrp` 客户端）；本批把它实现为 `@media/core` 的共享 `altwolia`/`vrp` 客户端，再由构建工具 `tools/stash_altwolia.mjs` 为每个站点生成 `scripts/stash_*.js`。

- 客户端：请求站点首页，从 `window.env = {…};` 解析 Algolia `applicationID`/`apiKey`（VirtualRealPorn 改用 `data-algolia-app-id`/`data-algolia-search-key`），再 `POST https://<app>-dsn.algolia.net/1/indexes/<index>/query`，带 `X-Algolia-*`/`Origin`/`Referer`/`User-Agent`。索引 `all_scenes`（`clip_id`）、`all_photosets`（`set_id`）、`all_actors_latest_desc`（`actor_id`）；搜索/片段按标题/日期/导演/简介相似度排序。`vrp` 按网络各站点的 `vrn_<site>_videos`/`_models` 索引扇出查询。
- 映射：编号→`catalog_number`、时长→`runtime`、分类/内容标签→`genres`、演员→`credits`，图片经 `images03-fame.gammacdn.com`/`transform.gammacdn.com` 还原。
- 站点后处理（片商改名/父级、伙伴频道 studio、URL 构造与改写、`append_scene_number`、retired 站点补自有 URL、PlayboyTV 标题与自定义链接）逐一对齐各 `.py`/`.yml` 的 `postprocess`，由 `CONFIG` 注入。
- 生成 34 个 `stash_*.js`，能力依上游实际入口（部分站点媒体仅 `url`，图库仅 `url` 或省略）。全部 `default_enabled: false`。
- `docs/stash-community-inventory.json` 为 34 份 `.yml` 补写 `implementation`，`ported_rule_files`/`ported_js_scripts` 更新为 510/509；`all_bundled_modules_compile_and_validate` 计数同步为 526/519（`scripts/` 共 526 个模块，成人分类 519）。
- 新增逐站夹具 `src/runner/tests/stash_altwolia.rs`：AdultTime（`media.url`，成员链接改写 + 公共链接前插）、BSkow（`append_scene_number`）、Wicked（伙伴频道 studio + 场景号分隔符）、OpenLife（retired 站点补自有 URL）、PlayboyTV（标题拼接与双链接/图片）、VirtualRealPorn（`media.search` 多索引扇出）。`src/runtime/core.test.mjs` 增补 `altwolia` 助手单测（`clean_text`、场景号/标题、URL 构造、伙伴 studio）。

已知限制（脚本头部与计划 §4.4 同步记录，不伪装为成功）：

- group（影片/剧集）在本项目没有模型与接口，`movieByURL`/`groupByURL` 不迁移。
- `has_own_site` 的 HEAD 重定向判定改为 `config.retired` 显式名单，等价性以该名单为界。
- 需要跨站补全（发行日期、own-site 演员链接）的支路改为单站点查询，跨站补充不再执行。
- `<app>-dsn.algolia.net` 通过 `*.algolia.net` 通配放行；首页令牌若发生跨源重定向，受运行器同源重定向限制可能失败并保留真实错误。

105 项 Rust 测试、65 项 Node.js 测试、`cargo fmt --check`、Clippy（`-D warnings`）通过。未对该批站点发起真实上游请求。

## 阶段 3-C（首支）：FAKNetwork 共享客户端（5 规则）

FaKings、MadLifes、Nigged、PepePorn、PornerMates 五份规则共用 `scrapers/FAKNetwork/scrape.py`；本批把它实现为 `@media/core` 的共享 `faknetworks` 客户端，并由构建工具 `tools/stash_faknetworks.mjs` 用 `python3` 的 `ast` 从上游 `sites.py` 提取静态表，为每个产品嵌入它需要的 `slug_index`/`studio_map` 切片后生成 `scripts/stash_<id>.js`。

- 客户端：`GET /v1/public/videos/{slug}?lang=` 取详情、`GET /v1/search?...&limit=10` 取搜索、`GET /v1/categories?...&take=1000` 建编号→标题标签表（按 `product|lang` 单次执行缓存）；封面按 `screenshot`→`portada_<profile>`→播放器候选顺序对前几项发 HEAD 取首个 200，否则回退最后一个。
- 映射：`filename`→编号、描述去 HTML、分类经标签表回退原名、演员头像与 `actrices-porno`/LoverFans 链接、`serie.slug` 经切片表解析片商（含父级）；统一经既有的 `aylo_to_media` 转 TMDB 风格模型。
- 生成 5 个 `stash_*.js`，能力 `media: search/fragment/url`，`default_enabled: false`；`manifest.domains` 含 `<product>.com`/`www.` 形式、`api.faknetworks.com`、`almacen-faknetworks.b-cdn.net`、`player.faknetworks.com`。
- `docs/stash-community-inventory.json` 为 5 份 `.yml` 补写 `implementation`，`ported_rule_files`/`ported_js_scripts` 更新为 515/514；`all_bundled_modules_compile_and_validate` 计数同步为 531/524（`scripts/` 共 531 个模块，成人分类 524）。
- 新增夹具 `src/runner/tests/stash_faknetworks.rs`：FaKings `media.url`（标签表映射、`milf-club`→MILF Club 片商、截图 404 后回退 profile 封面、演员/描述/编号）、FaKings `media.search`（搜索摘要与主页）、PepePorn `media.fragment`（无 URL 时把 `catalog_number` 当 `/video/{code}` slug，单候选封面不发 HEAD）。

已知限制（脚本头部与计划 §4.5 同步记录）：

- 上游在 404 时读取旧链接重定向 `Location`（或 `NEXT_REDIRECT` 摘要）恢复改名 slug；运行器跟随重定向但不暴露最终 URL，该恢复路径不迁移，旧链接返回“未找到匹配的场景”。
- 五份上游 `.yml` 仅声明场景入口，不涉及 group；本项目仍无 group 资源。

108 项 Rust 测试、65 项 Node.js 测试、`cargo fmt --check`、Clippy（`-D warnings`）通过。未对该批站点发起真实上游请求。

## 阶段 3-C（第二支）：独立 REST/JSON 脚本（FetishKitsch、Williamhiggins，2 规则）

两只是无共享库的单站点脚本，各自手写为 `scripts/stash_<id>.js`，仅依赖 `@media/core` 的 `http`/`json`/`item`/`parse_date`/`clean`，无需扩展宿主能力。

- `stash_fetishkitsch.js`：`sceneByURL`。取页面后从 Next.js `__NEXT_DATA__` 提取 `props.pageProps.post`；下划线转空格，`publishDate` 按 `Jan 2, 2006` 转日期、`shootCode`→编号、`videoLength`→时长、`videoThumbnail`→封面，片商固定 FetishKitsch。缺 payload 抛错，不返回假成功。
- `stash_williamhiggins.js`：`sceneByURL`。解析 `host`/set ID（六个合作站点白名单），`/api/set/data?setid=` 取数据、`/api/set/more-info?id=` 弹窗正则取演员并按名去重；`DD/MM/YYYY`→日期、`videoduration_min/sec` 求秒数、相对封面补域名、`category_name` 作为标题前缀与标签。
- 能力均为 `media: ["url"]`，`default_enabled: false`；`manifest.domains` 仅列各自站点（Williamhiggins 列六个主机裸域与 `www.`）。
- `docs/stash-community-inventory.json` 为 2 份 `.yml` 补写 `implementation`，`ported_rule_files`/`ported_js_scripts` 更新为 517/516；`all_bundled_modules_compile_and_validate` 计数同步为 533/526。
- 新增夹具 `src/runner/tests/stash_standalone.rs`：FetishKitsch `media.url`（`__NEXT_DATA__` 解析、字段映射、下划线替换、日期/时长）与缺 payload 抛错；Williamhiggins `media.url`（JSON + 弹窗正则、演员去重、标题前缀、日期/时长、相对封面）与外部主机拒绝。

已知限制（脚本头部与计划 §4.6 同步记录）：

- FetishKitsch 的 `production_date`（拍摄日期）在本项目媒体模型中没有对应字段，丢弃。
- Williamhiggins 的片商层级只保留子片商名，父级 `William Higgins` 在 `production_companies` 模型中没有 parent 字段，丢弃。

112 项 Rust 测试、65 项 Node.js 测试、`cargo fmt --check`、Clippy（`-D warnings`）通过。未对这些站点发起真实上游请求。

## 阶段 3-C（第三支）：Redgifs 匿名令牌 API（1 规则）

`scripts/stash_redgifs.js` 手写自 `scrapers/Redgifs/Redgifs.py`，覆盖上游全部入口：`sceneByURL`/`sceneByName`/`sceneByFragment`/`sceneByQueryFragment`（映射本服务 `media` 的 `url`/`search`/`fragment`）与 `imageByURL`/`imageByFragment`（`image` 的 `url`/`fragment`）。

- 鉴权：`GET https://api.redgifs.com/v2/auth/temporary` 取匿名令牌，单次执行内以 `Map` 缓存；`GET https://api.redgifs.com/v2/gifs/{id}?users=yes` 带 `Authorization: Bearer`，ID 一律转小写。非 200 视为未找到（`allow_not_found` 容忍 404）。
- 映射：`createDate`（unix）→日期、`description`→简介、`tags`→标签、`duration` 四舍五入为秒、`urls.poster`→封面；`user.name` 作片商、`socialUrl*` 汇总为演员链接，`username` 与 `name` 不同时追加为第二演员。媒体经 `item()` 转 TMDB 风格模型，图片直接产出 `ImageDetails`（`studio` 为纯字符串、`performers` 为 `PerformerLink`）。
- 片段：上游读取 `urls`/`files` 数组，本服务 `FragmentBody` 只提供 `title`/`catalog_number`/`filename`/`fingerprint`；改为在这些字段上依次做 `redgifs.com/watch/<id>`、`Redgifs_<id>`、`[...]` 提取，再回退到名称中最长的三个字母单词（ID 为三词连写）。候选去重转小写后逐个尝试。
- 能力：`media: search/url/fragment`、`image: url/fragment`，`default_enabled: false`；`manifest.domains` 为 `redgifs.com`/`www.redgifs.com`/`api.redgifs.com`。
- `docs/stash-community-inventory.json` 为 `scrapers/Redgifs/Redgifs.yml` 补写 `implementation`，`ported_rule_files`/`ported_js_scripts` 更新为 518/517；`all_bundled_modules_compile_and_validate` 计数同步为 534/527。
- 新增夹具 `src/runner/tests/stash_redgifs.rs`（6 项）：`media.url`（令牌头、日期/时长/标签/片商/双演员）、片段 `[...]` 标题与最长单词回退、`image.url`（`studio` 字符串、演员链接、封面）、纯文本搜索返回空、缺失 GIF 抛错。

已知限制（脚本头部与计划 §4.7 同步记录）：

- 片段输入不含上游读取的 `urls`/`files`，ID 提取改基于 `title`/`catalog_number`/`filename`。
- Redgifs 记录没有标题，媒体与图片均以 GIF ID 作为显示标题。
- 匿名令牌不落盘缓存，每次调用重新申请。

118 项 Rust 测试、65 项 Node.js 测试、`cargo fmt --check`、Clippy（`-D warnings`）通过。未对 Redgifs 发起真实上游请求。

## 阶段 3-C（第四支）：MilitaryClassified、VNAGirls HTML 场景脚本（2 规则）

两只 `sceneByURL` HTML 脚本手写自 `scrapers/MilitaryClassified/MilitaryClassified.py` 与 `scrapers/VNAGirls/VNAGirls.py`，仅导入 `@media/core` 的 `http`/`xpath`/`item`/`absolute`/`clean`/`parse_date`：

- `scripts/stash_militaryclassified.js`：从 `#BodyContainer` 首个 `<h4>` 取 slug，走 `ClassicSearch.pl?search=<slug>` 搜索页取 `RecruitBoxText` 文本，按 slug 前缀精确匹配（否则首条）；据 `/` 后描述与 `-` 分隔演员词构造标题（单演员带编号、多演员以 `&` 连接）。日期取 `MovieBlurb > .Right` 的 `YYYY-MM-DD`，简介取 `HOW IT WENT DOWN` 之后的同级 `<p>`，封面取 `<video poster>` 经 `absolute` 补全；演员由 slug 解析（`BUKAKKE` 跳过、单字母连写、`TJ`/`JJ` 大写），片商固定、导演入 `credits.crew`。
- `scripts/stash_vnagirls.js`：覆盖 32 个 VNA 站点。标题取 `customcontent` 的 `<h1>`（回退 `<head><title>`），简介取 `customhcolor2` 并剔除嵌套 `<h3>/<h4>`、`<br>` 转空格后折叠空白；`date-and-covers .date` 按 `January 2 2006` 解析；演员取首个 `<h3>`（剔除嵌套 `<h4>` 文本）逗号切分、标签取首个 `<h4>`；封面优先 `sd3.php?show=file` 内联图，否则由 `trailer_<id>` 拼 `/sd3.php?show=file&path=/videos/<id>/thumb_1.jpg`，相对资源按页面 origin 补全；站点根域映射片商。
- 能力均为 `media: ["url"]`，`default_enabled: false`；`manifest.domains` 为 MilitaryClassified 的裸域与 `www.`，VNAGirls 为 32 站点的裸域与 `www.`。
- `docs/stash-community-inventory.json` 为 2 份 `.yml` 补写 `implementation`，`ported_rule_files`/`ported_js_scripts` 更新为 520/519；`all_bundled_modules_compile_and_validate` 计数同步为 536/529。
- 新增夹具 `src/runner/tests/stash_html_standalone.rs`（6 项）：MilitaryClassified `media.url`（slug 搜索标题补全、日期、多段落简介折叠、封面绝对化、片商/演员/导演 crew）、多演员与 `TJ` 特殊名、空标题抛错；VNAGirls `media.url`（标题/简介/日期/封面/片商/演员/标签）、嵌套标题剔除与 Trailer 封面回退、缺内容抛错。

已知限制（脚本头部与计划 §4.8 同步记录）：

- MilitaryClassified 上游把封面转 base64 data URI 绕过防盗链；本服务只回传 URL，保留原始封面链接。
- MilitaryClassified 上游设置 `director`；本模型无导演字段，改为 `credits.crew`（job `Director`）。
- VNAGirls 上游为各站挂 `{name: VNA Girls}` 片商父级（两站除外）；本模型 `production_companies` 无 parent 字段，父级丢弃。
- VNAGirls 上游用 lxml `drop_tree()` 移除嵌套标题；本移植在原始标记上以正则等价剔除后折叠空白。

124 项 Rust 测试、65 项 Node.js 测试、`cargo fmt --check`、Clippy（`-D warnings`）通过。未对这两站发起真实上游请求。

## 阶段 3-C（第五支）：SARJ-LLC MetArt Network JSON API（2 规则文件）

单一 `scripts/stash_sarj_llc.js` 手写自 `scrapers/SARJ-LLC/SARJ-LLC.py`，并接管声明式 `scrapers/SARJ-LLC-JSON.yml` 的 `galleryByURL`/`performerByURL`。仅导入 `@media/core` 的 `clean`/`http`/`item`/`query`：

- URL 读取：`/<model>/<slug>/movie|gallery/<date>/<NAME>` 取末两段为日期与名称，`GET /api/movie|gallery?name=..&date=..`；图库端点未命中时回退 `movie`。
- 场景搜索：`https://metartnetwork.com/api/search-results?searchPhrase=..&pageSize=30&sortBy=relevance&page=..`，按 `type==="MOVIE"` 以 `item.path` 去重分页收集；演员搜索取 `type==="model"`。
- 演员 URL：由 slug 还原姓名，`GET /api/model?name=..&order=DATE&direction=DESC`。
- `siteUUID` 经 17 项映射得到片商名与站点域；封面/头像前缀 `https://cdn.metartnetwork.com/<uuid><path>`。
- 能力为 `media: ["search","url"]`、`gallery: ["url"]`、`performer: ["search","url"]`，`default_enabled: false`；`manifest.domains` 为 16 站点的裸域与 `www.`。
- `docs/stash-community-inventory.json` 为两份 `.yml` 补写 `implementation`，`ported_rule_files`/`ported_js_scripts` 更新为 522/520；`all_bundled_modules_compile_and_validate` 计数同步为 537/530。
- 新增夹具 `src/runner/tests/stash_sarj_llc.rs`（7 项）：场景 `media.url`（请求 URL、标题/目录号/日期/简介/时长/封面/片商/标签/演员头像/导演 crew）、场景搜索、图库 `gallery.url`（图库端点与电影端点回退）、演员 `performer.url`（性别/族裔/国家/身高/体重/三围/发色/瞳色/头像）、演员搜索、缺失场景抛错。媒体搜索结果为 `MediaSummary`，不含 `credits`（详情字段仅在 `details` 输出）。

已知限制（脚本头部与计划 §4.9 同步记录）：

- 片段入口不迁移：本服务片段体仅含 `title`/`catalog_number`/`filename`/`fingerprint`，上游片段依赖 `urls`/`date`。
- 上游场景 `director` 与图库 `photographer` 无对应字段：导演降级为 `credits.crew`（job `Director`），图库摄影师丢弃。
- 上游把各站点嵌套在 "MetArt Network" 父级下；`production_companies` 无 parent 字段，仅保留子片商名。
- 本模型无演员标签列表，上游演员标签丢弃。
- 声明式 `SARJ-LLC-JSON.yml` 的演员头像用 `cdn77.metartnetwork.com`，本脚本沿用 Python 规则的 `cdn.metartnetwork.com`。

131 项 Rust 测试、65 项 Node.js 测试、`cargo fmt --check`、Clippy（`-D warnings`）通过。未对该站发起真实上游请求。

## 阶段 3-C（第六支）：ModelCentroAPI 商店 JSON API（1 规则，99 站点）

单一 `scripts/stash_modelcentroapi.js` 手写自 `scrapers/ModelCentroAPI/ModelCentroAPI.py`（99 个 URL 主机，`.com` 与 `.xxx/.net/.me/.art/.club` 混合）。常量表（`studio_map` 101、`fixed_performers` 48、`default_tags` 60、`tags_need_splitting` 1）由上游 Python AST 直接抽取生成，避免转写误差。仅导入 `@media/core` 的 `dig`/`http`/`item`/`query`：

- 密钥提取：`https://<host>/` 的 `_fox_init` 脚本块取 `ah`（反转）与 `aet`，拼 `/sapi/<key1>/<key2>/<method>`；首页失败时回退场景页。
- `/scene/<id>` 走 `content.load`（`transitParameters[v1]`/`preset`）；`/product/<id>` 走 `Store.getProductList`（带 `fields[...]` 取内容），无 `publishDate` 时再发不带字段的请求取 `listedAt` 作为日期。
- 演员经 `model.getModelContent` 的 `stageName` 并按站点补 `fixed_performers`；标签为 `alias` 加 `default_tags`（`rexringoxxx.xxx` 整串按空格拆分）；片商经 `studio_map`。
- 能力为 `media: ["url"]`，`default_enabled: false`；`manifest.domains` 为 99 站点的裸域与 `www.`（198 项）。
- `docs/stash-community-inventory.json` 补写 `implementation`，`ported_rule_files`/`ported_js_scripts` 更新为 523/521；`all_bundled_modules_compile_and_validate` 计数同步为 538/531。
- 新增夹具 `src/runner/tests/stash_modelcentroapi.rs`（6 项）：场景 URL（密钥反转、Referer、`content.load` 查询串、标题/简介/日期/封面/片商/标签顺序/演员去重）、商店产品 URL（`Store.getProductList` 取内容 + `listedAt` 日期 + 白名单演员）、首页无密钥回退场景页、`rexringoxxx.xxx` 标签拆分、缺失内容抛错、外部主机拒绝。

已知限制（脚本头部与计划 §4.10 同步记录）：

- 只迁移 `sceneByURL`：上游无其它入口。
- 上游将 API 标识缓存到磁盘 24 小时；本沙箱无跨请求状态，每次执行重新提取。
- 运行器不跨源跟随重定向；裸域与 `www.` 互跳的站点需传入实际服务域名。
- 上游在 API 无标题时返回空标题；本模型要求非空标题，此类场景抛错。

137 项 Rust 测试、65 项 Node.js 测试、`cargo fmt --check`、Clippy（`-D warnings`）通过。未对该站发起真实上游请求。

## 阶段 3-C（第七支）：Fundorado 视频云 JSON API（1 规则，49 站点）

单一 `scripts/stash_fundorado.js` 手写自 `scrapers/Fundorado/Fundorado.py`，覆盖 `Fundorado.yml` 入口与 Python `OWN_SITES` 并集的 49 个站点。常量表（`OWN_SITES` 45、`LABEL_STUDIOS` 37、`LABEL_SITES` 9、`BIC_COLLECTION_ID` 2）由上游 Python AST 直接抽取生成。仅导入 `@media/core` 的 `dig`/`http`/`item`/`query`，直连 `https://api.fundorado.com`：

- URL 正则取站点与视频 ID，`GET /api/videodetail/<id>` 取 `video`；`video` 缺失或 `id` 为空抛错；非 `HOSTS` 主机拒绝。
- 片商优先按 `labels` 命中 `LABEL_STUDIOS`，否则 `OWN_SITES[host]`；均无且存在 `studio_id` 时 `GET /api/meta/studiobyids?ss=<id>` 取名称；`collection_id == 2` 或 `LABEL_SITES` 命中改写 `homepage` 规范站点。
- 日期取 `publication_date` 加 2 小时后取 UTC 日期（阿姆斯特丹午夜）；封面依次取 `artwork`/`artwork_f16`/`cover` 的 `original`/`large`，相对路径补 `https://s01.uni73d.net`。
- 能力为 `media: ["url"]`，`default_enabled: false`；`manifest.domains` 为 49 站点的裸域与 `www.`（98 项）加 `api.fundorado.com`。
- `docs/stash-community-inventory.json` 补写 `implementation`，`ported_rule_files`/`ported_js_scripts` 更新为 524/522；`all_bundled_modules_compile_and_validate` 计数同步为 539/532。
- 新增夹具 `src/runner/tests/stash_fundorado.rs`（6 项）：场景 URL（label 片商、+2 小时日期、封面 CDN、别名回退、演员顺序）、`collection_id=2` 改写 teencoreclub 主机、`studio_id` 回退查询、批量迁移旧视频省略年份日期、缺失视频抛错、外部主机拒绝。

已知限制（脚本头部与计划 §4.11 同步记录）：

- 只迁移 `sceneByURL`：上游无搜索与详情入口。
- 上游把 `studio_id` 名称缓存到磁盘；本沙箱无跨请求状态，每次按需重查。
- 上游把网络站点嵌套在父片商下；`production_companies` 无 parent 字段，仅保留子片商。
- 批量迁移旧视频仅有年份，本模型要求 `YYYY-MM-DD`，故不输出日期。

143 项 Rust 测试、65 项 Node.js 测试、`cargo fmt --check`、Clippy（`-D warnings`）通过。未对这些站点发起真实上游请求。

## 阶段 3-C（第八支）：AMAMultimedia release JSON API（1 规则，40 站点）

单一 `scripts/stash_amamultimedia.js` 手写自 `scrapers/AMAMultimedia/scrape.py`，覆盖 `AMAMultimedia.yml` 的 40 个站点。`studio_hierarchy`（4 网络、80 子站）由上游 Python AST 直接抽取生成，`SITE_MAP` 在运行时派生。仅导入 `@media/core` 的 `dig`/`http`/`item`：

- URL 末段为 slug，`GET https://<host>/api/releases/<slug>` 带 `x-site: <host>`；非 `HOSTS` 主机拒绝。
- 片商 slug 取 `site.slug`（命中层级表）否则 `sponsor.cachedSlug`；命中则用子站名，否则 `sponsor.name`；父网络无字段丢弃。
- 规范 URL 由 slug→站点前缀表生成（Fuck You Cash 去连字符、PORN+/Porn Pros 归网络域、Gay Room 前置 `gayroom`），仅保留首个 homepage。
- 日期取 `releasedAt` 前 10 位（非 ISO 前缀按 Date 解析取 UTC）；封面取 `posterUrl`/`thumbUrl`/`thumbUrls[]` 首个带路径且去查询串；标签下划线转空格；演员取 `actors[].name`。
- 能力为 `media: ["url"]`，`default_enabled: false`；`manifest.domains` 为 40 站点裸域与 `www.`（80 项）。
- `docs/stash-community-inventory.json` 补写 `implementation`，`ported_rule_files`/`ported_js_scripts` 更新为 525/523；`all_bundled_modules_compile_and_validate` 计数同步为 540/533。
- 新增夹具 `src/runner/tests/stash_amamultimedia.rs`（5 项）：场景 URL（`x-site` 头、slug 小写、日期、封面去查询串、标签下划线替换、子站片商、层级段名）、Gay Room 跨站规范 URL、sponsor 回退与裸封面跳过、缺标题抛错、外部主机拒绝。

已知限制（脚本头部与计划 §4.12 同步记录）：

- 只迁移 `sceneByURL`：上游无搜索与详情入口。
- 演员性别在 `credits.cast` 无字段，丢弃。
- 上游跨站影片输出多个站点 URL；本模型仅保留单个 homepage。

148 项 Rust 测试、65 项 Node.js 测试、`cargo fmt --check`、Clippy（`-D warnings`）通过。未对这些站点发起真实上游请求。

## 阶段 3-C（第九支）：AuntJudys HTML 场景页（1 规则，2 站点）

单一 `scripts/stash_auntjudys.js` 手写自 `scrapers/AuntJudys/AuntJudys.py`，覆盖 `auntjudys.com` 与 `auntjudysxxx.com`。仅导入 `@media/core` 的 `clean`/`http`/`item`/`xpath`：

- 固定桌面 `User-Agent` 直接 `GET` 场景页；非 `HOSTS` 主机拒绝。
- 标题取 `title_bar_hilite` 文本末项；日期取 `update_date` 的 `MM/DD/YYYY` 补零为 `YYYY-MM-DD`；简介取 `update_description` 末项；演员取 `update_models` 链接首文本；标签取 `update_tags` 链接文本。
- 片商按主机判定：`auntjudys.com` 为 `Aunt Judy's`，否则 `Aunt Judy's XXX`。
- 图片/编号发现：从首个模型链接出发最多 50 跳，匹配 `//div[a[@href='<scene-url>']]` 后取 `@data-setid` 与 `./a/img/@src0_4x`（绝对化并把 `-4x` 换成 `-full`）；未命中沿 `pagenav` 的 `>` 翻页；任一步失败吞掉并保留场景元数据。

夹具 `src/runner/tests/stash_auntjudys.rs`（6 项）：场景 URL（标题/日期补零/简介/演员/标签/片商、画廊编号与 `-full` 封面、UA 头）、画廊分页第二页命中、`auntjudysxxx.com` 片商变体、画廊请求失败仍返回场景元数据、缺标题抛错、外部主机拒绝。

已知限制（脚本头部与计划 §4.13 同步记录）：

- 只迁移 `sceneByURL`：上游无搜索与详情入口。
- 上游把模型画廊相对链接原样传给 `urllib`（通常因缺少 scheme 失败）；本端口以页面 origin 解析为绝对地址后再请求，属必要修复。
- 分页发现上限 50 跳；超限或失败时编号/封面留空。

`docs/stash-community-inventory.json` 补写 `implementation`，`ported_rule_files`/`ported_js_scripts` 更新为 526/524；`all_bundled_modules_compile_and_validate` 计数同步为 541/534。

154 项 Rust 测试、65 项 Node.js 测试、`cargo fmt --check`、Clippy（`-D warnings`）通过。未对这些站点发起真实上游请求。

## 阶段 3-C（第十支）：AVMoo 三站点 JSON API（1 规则，3 站点）

单一 `scripts/stash_avmoo.js` 手写自 `scrapers/AVMoo/AVMoo.py`，覆盖 `avmoo.shop`/`avsox.click`/`avheat.shop`。仅导入 `@media/core` 的 `http`/`item`：

- URL 解析 `https://<host>/<lang>/<kind>/<id>`（kind=movies/actresses），语言 `en/ja/zh/cn/tw` 回退 `en`；非三站点或种类不符抛错。
- `POST https://<host>/<prefix>/data/api/<method>`（`Content-Type: application/json`）：`getMovie {movieId}` / `getStar {starId}`；`code!=200` 抛错。
- 多语言键回退；别名取 `starName_*` 非空去重排序；图片 `jp.netcdn.space`→`pics.dmm.co.jp`，`nowprinting` 丢弃。
- 场景：标题/番号/简介/日期/时长（分钟×60）/片商/导演 crew/标签/演员 cast（名+头像）。
- 演员：名字、`urls`/`id`、别名、生日、身高、三围（B/C/W/H 齐备）、头像。

夹具 `src/runner/tests/stash_avmoo.rs`（7 项）：场景 POST+详情映射、语言回退与 `nowprinting` 丢弃/`length=1` 省略时长、演员 POST+模型映射（别名/身高/三围/头像）、演员缺头像与三围保持未知、接口 `code!=200` 抛错、缺演员数据抛错、外部主机与种类不符拒绝。

已知限制（脚本头部与计划 §4.14 同步记录）：

- 本项目无 group 资源，`groupByURL` 不迁移。
- 场景演员的内嵌完整档案在本模型 `credits.cast` 只有名字/头像。
- 上游不设演员性别，本端口留空。

`docs/stash-community-inventory.json` 补写 `implementation`，`ported_rule_files`/`ported_js_scripts` 更新为 527/525；`all_bundled_modules_compile_and_validate` 计数同步为 542/535。

161 项 Rust 测试、65 项 Node.js 测试、`cargo fmt --check`、Clippy（`-D warnings`）通过。未对这些站点发起真实上游请求。

## 阶段 3-C（第十一支）：Got2Pee HTML 场景页（1 规则）

单一 `scripts/stash_got2pee.js` 手写自 `scrapers/Got2Pee/Got2Pee.py`，覆盖 `got2pee.com`。仅导入 `@media/core` 的 `clean`/`http`/`item`/`xpath`：

- 仅 `sceneByURL`；非 `got2pee.com` 主机抛错。
- 场景页取 `//h1` 标题、`//div[@class='video-trailer']//img/@src` 封面（相对地址以站点根解析绝对）、`//div[@class='movie-description']/text()` 拼接简介、`Duration:` 兄弟文本按 `(\d+)' (\d+)''` 求时长、`//span[@class='tags-list']//a/text()` 去 `#` 作标签、片商固定 `Got2Pee`。
- 日期仅存在于“相关视频”列表：重放上游固定绝对 XPath `.../div[12]/section/.../div[1]/a/@href` 与 `.../div[2]/span[2]/text()`，遍历相关页至多 10 跳，命中主场景 URL 时取对应日期并解析为零填充 ISO；任何失败仅省略日期。
- 主场景页只取一次并复用（上游会重新抓取）。

夹具 `src/runner/tests/stash_got2pee.rs`（4 项）：场景 URL 映射详情并以相关列表得到日期、无相关列表时省略日期而保留元数据、缺标题抛错、外部主机拒绝。

已知限制（脚本头部与计划 §4.15 同步记录）：

- 仅移植 `sceneByURL`（上游无搜索）。
- `groupByURL` 不涉及。
- 相关列表遍历上限 10 跳以约束工作量；失败即省略日期。

`docs/stash-community-inventory.json` 补写 `implementation`，`ported_rule_files`/`ported_js_scripts` 更新为 528/526；`all_bundled_modules_compile_and_validate` 计数同步为 543/536。

165 项 Rust 测试、65 项 Node.js 测试、`cargo fmt --check`、Clippy（`-D warnings`）通过。未对上游站点发起真实请求。

## 阶段 3-C（第十二支）：RealJamVR 场景/图库/演员综合（1 规则）

单一 `scripts/stash_realjamvr.js` 手写自 `scrapers/RealJamVR/RealJamVR.py`（`sceneByName`）与 `RealJamVR.yml`（声明式 `sceneByURL`/`galleryByURL`/`performerByURL`），覆盖 `realjamvr.com`/`porncornvr.com`：

- 搜索：表单 `POST /search/`（`search=<keyword>`），`scenes[]` 映射为媒体摘要。
- 场景：`//h1`、ld+json `uploadDate`/`actor`、`//title` 片商、`collapse-content` 简介、`#video-player//@poster`、标签（时间标记改写 `Virtual Reality`）；规范 URL 由 `address.png` alt 与 `btn btn-m1` href 经 `(.+)\|.+\?next=(.+)` 生成。
- 图库：由同一场景页标题/日期/演员/标签/简介/片商生成 `GalleryDetails`。
- 演员：`Gender:`/`Birth Place:`/`Date of Birth:`/`Height:`/`Weight:`/`Hair color:`/`Eyes color:`/`Tattoo:`/`Piercing:` 与 `actor-view` 封面。

夹具 `src/runner/tests/stash_realjamvr.rs`（6 项）：场景映射（标题/简介/日期/规范 URL/封面/标签/片商/演员）、缺标题抛错、图库映射、演员档案（性别/生日/国家/身高/体重/头发眼色/纹身穿孔/封面）、搜索表单 POST 与摘要、外部主机拒绝。

已知限制（脚本头部与计划 §4.16 同步记录）：

- `sceneByQueryFragment` 不迁移（片段输入无 URL）。
- 演员性别不在模型允许集合时置空。
- 演员标签本模型无字段，丢弃。

`docs/stash-community-inventory.json` 补写 `implementation`，`ported_rule_files`/`ported_js_scripts` 更新为 529/527；`all_bundled_modules_compile_and_validate` 计数同步为 544/537。

171 项 Rust 测试、65 项 Node.js 测试、`cargo fmt --check`、Clippy（`-D warnings`）通过。未对上游站点发起真实请求。

## 阶段 3-C（第十三支）：PetersKingdom WordPress REST（1 规则，8 站点）

单一 `scripts/stash_peterskingdom.js` 手写自 `scrapers/PetersKingdom/PetersKingdom.py`，覆盖 8 个 WordPress 站点：

- 场景 HTML 经正则取 `wp-json/wp/v2/videos/<id>` 接口地址，`?_embed=1` 取影片 JSON，`https://<host>/wp-json` 取站点名。
- 标题/日期/简介（去标签解实体）/封面/分类标签映射；演员由 `Starring`、`jet-listing-dynamic-terms__link`、`single-video__cast-list-item` 链接文本组成，空文本回退 `data-balloon`。

夹具 `src/runner/tests/stash_peterskingdom.rs`（3 项）：场景映射（标题/简介/日期/封面/标签/片商/演员含 tooltip 回退）、缺 WordPress 链接抛错、外部主机拒绝。

已知限制（脚本头部与计划 §4.17 同步记录）：

- 仅 `sceneByURL`。
- 片商父级无模型字段丢弃。
- 演员 URL 无模型字段丢弃。

`docs/stash-community-inventory.json` 补写 `implementation`，`ported_rule_files`/`ported_js_scripts` 更新为 530/528；`all_bundled_modules_compile_and_validate` 计数同步为 545/538。

174 项 Rust 测试、65 项 Node.js 测试、`cargo fmt --check`、Clippy（`-D warnings`）通过。未对上游站点发起真实请求。

## 阶段 3-C（第十四支）：NoodleDude Astro island（1 规则）

单一 `scripts/stash_noodledude.js` 手写自 `scrapers/NoodleDude/NoodleDude.py`，覆盖 `noodledude.io`：

- `//astro-island[@props]` 中 `component-url` 含 `/Player.` 的节点，递归解码 Astro `[type,value]` props 后取 `initialVideo`。
- 场景：标题 `og:title` 去末段、毫秒时间戳日期、`length` 时长、`description` 块文本、`songs`、封面、标签、演员（名字+头像）。
- 演员：名字/链接/别名/生日/简介/头像。

夹具 `src/runner/tests/stash_noodledude.rs`（4 项）：场景 props 解码映射、缺 island 抛错、演员档案映射、外部主机拒绝。

已知限制（脚本头部与计划 §4.18 同步记录）：

- 仅 `sceneByURL`/`performerByURL`。
- `credits.cast` 仅名字与头像。
- 无标题场景抛错。

`docs/stash-community-inventory.json` 补写 `implementation`，`ported_rule_files`/`ported_js_scripts` 更新为 531/529；`all_bundled_modules_compile_and_validate` 计数同步为 546/539。

178 项 Rust 测试、65 项 Node.js 测试、`cargo fmt --check`、Clippy（`-D warnings`）通过。未对上游站点发起真实请求。

## 阶段 3-C（第十五支）：MilkyCat 商店页表格与封面探测（1 规则）

单一 `scripts/stash_milkycat.js` 手写自 `scrapers/MilkyCat/MilkyCat.py`，覆盖 `milky-cat.com`/`milkycat.com`：

- 场景：查询串取编号后规范到 `indexe.php?<id>`，`product_2` 表中 `count(td)=2` 行按 `td[1]`/`td[2]` 对齐为 `title No`/`update`/`total time`/`category`，映射番号、`YYYY.M.D` 日期、`N min` 时长（秒）、分类标签。
- 简介：`main_p` 段落排除 `d_cn`/`d_fr` 与含 `?help`/`?vrfaq`/`afesta.tv` 链接者，`<br>` 还原换行，过滤商店通告后拼接。
- 封面：`a.jacket/@href` → `parts/package/<id>f.jpg` → `a.jacket/img/@src` 去重后用受控 `HEAD` 取首个可访问地址。
- 搜索取 `MCtitle`/`title_link`；片段从标题/文件名词干提取编号并搜索唯一命中。

夹具 `src/runner/tests/stash_milkycat.rs`（6 项）：场景表格/封面映射、缺标题抛错、搜索摘要、片段按文件名搜索、无编号抛错、外部主机拒绝。

已知限制（脚本头部与计划 §4.19 同步记录）：

- 媒体模型折叠 `overview` 段落换行。
- 片段无 URL，`sceneByQueryFragment` 的 `urls` 分支不可达。
- 相对 href 封面候选被跳过。

`docs/stash-community-inventory.json` 补写 `implementation`，`ported_rule_files`/`ported_js_scripts` 更新为 532/530；`all_bundled_modules_compile_and_validate` 计数同步为 547/540。

184 项 Rust 测试、65 项 Node.js 测试、`cargo fmt --check`、Clippy（`-D warnings`）通过。未对上游站点发起真实请求。

## 阶段 3-C（第十六支）：Babepedia 演员传记表（1 规则）

单一 `scripts/stash_babepedia.js` 手写自 `scrapers/Babepedia/Babepedia.py`，覆盖 `babepedia.com`，只声明 `performer: ["search", "url"]`：

- 演员页：`h1#babename` 姓名、`h2#aka` 按 ` - ` 拆别名、`Born:`/`Died` 行 `following-sibling::span/a` + `(\d+)(?:st|nd|rd|th) of (\w+) (\d{4})` 解析日期、`Nationality` 旗帜 `fi fi-xx` 取国家码、`Ethnicity`/`Eye color`/`Hair color` 枚举映射、`Height`/`Weight` 数值、三围（有 `Bra/cup size` 时拼接）、`Tattoos`/`Piercings`、`biotext` 简介、`socialicons` 链接（onlyfans 改写）、首个画廊图作 `image`。
- 搜索：`ajax-search.php?term=` JSON，过滤 `type==='search'` 伪行。

夹具 `src/runner/tests/stash_babepedia.rs`（5 项）：演员档案完整映射、仅年份生日置空、缺姓名抛错、搜索过滤伪行、外部主机拒绝。

已知限制（脚本头部与计划 §4.20 同步记录）：

- 画廊图 data URI 内嵌未移植，仅保留首个 `image` URL。
- 仅出生年份时 `birth_date` 置空。
- `fake_tits`/从艺年起止无模型字段丢弃；长文本按模型上限截断。

`docs/stash-community-inventory.json` 补写 `implementation`，`ported_rule_files`/`ported_js_scripts` 更新为 533/531；`all_bundled_modules_compile_and_validate` 计数同步为 548/541。

189 项 Rust 测试、65 项 Node.js 测试、`cargo fmt --check`、Clippy（`-D warnings`）通过。未对上游站点发起真实请求。

## 阶段 3-C（第十七支）：Fit18 与 Thicc18 双站点（1 规则）

单一 `scripts/stash_fit18.js` 手写自 `scrapers/Fit18/Fit18.py` 与 `Fit18.yml`，覆盖 `fit18.com`、`thicc18.com` 及 `thicc18.team18media.app`，声明 `media: ["url"]`、`performer: ["url"]`（上游无 slug 搜索）：

- Fit18 影片/演员：`GET /api/<endpoint>?options=<json>`，`filters.slug.$eq` 取首条；影片映射标题/规范 URL/日期/富文本简介/时长/最大 JPEG 封面/标签/演员名，演员映射姓名/别名/身高体重/三围/头像 JPEG，身高缺失时回退 `Height:\s*(\d+)` 正则。
- Thicc18 影片：`POST` GraphQL `FindVideo`，携 `argonath-api-key`/`Origin`/`Referer` 头，映射标题/`description.long||short`（压缩空白、去 `In 60FPS.` 前缀）/时长/演员。
- Thicc18 演员（上游声明式）：`div.card.info` 的 `h1` 与 `div[h3='…']/h4` 解析姓名/身高/体重/三围。

夹具 `src/runner/tests/stash_fit18.rs`（7 项）：Fit18 影片 API 映射（含 options 过滤断言）、无结果抛错、演员映射、身高正则回退、Thicc18 GraphQL 提交（含头与变量断言）、Thicc18 声明式演员页、外部主机拒绝。

已知限制（脚本头部与计划 §4.21 同步记录）：

- 媒体演员仅有姓名，上游场景演员附带的模特 URL 丢弃（`performer.url` 仍返回）。
- 媒体简介将富文本段落换行折叠为空格。
- 演员标签无模型字段丢弃。

`docs/stash-community-inventory.json` 补写 `implementation`，`ported_rule_files`/`ported_js_scripts` 更新为 534/532；`all_bundled_modules_compile_and_validate` 计数同步为 549/542。

196 项 Rust 测试、65 项 Node.js 测试、`cargo fmt --check`、Clippy（`-D warnings`）通过。未对上游站点发起真实请求。

## 阶段 3-C（第十八支）：AnimeCharactersDatabase 角色档案（1 规则）

单一 `scripts/stash_animecharactersdatabase.js` 手写自 `scrapers/AnimeCharactersDatabase/AnimeCharactersDatabase.py` 与 `.yml`，覆盖 `animecharactersdatabase.com`，只声明 `performer: ["search", "url"]`：

- 每次请求带派生的 `Cookie: NOTABOT=<epoch>`。
- 演员页：summary 段落后 `character` 链接取名、`text-align: left` 文本为简介、`og:image` 为头像；左表取国籍/生日/出生年/三围/身高，右表末值取性别/眼色/发色；生日 `January 2 2006` 解析、三围去 `cm`、性别归一为模型枚举。
- 搜索：`searchall.php` 取 `tile3top` 名称/链接（至多 15），`character_q` 补作品名，缺失项逐条 `character_id` 回退，名称 `<name> (<franchise>)`。

夹具 `src/runner/tests/stash_animecharactersdatabase.rs`（4 项）：档案完整映射（含 NOTABOT 头断言）、缺姓名抛错、搜索补作品名（含缺失项回退）、外部主机拒绝。

已知限制（脚本头部与计划 §4.22 同步记录）：

- 演员标签无模型字段丢弃；上游标签前缀/开关未暴露。
- 搜索补作品名对缺失结果逐条请求，遵循上游限流警示。

`docs/stash-community-inventory.json` 补写 `implementation`，`ported_rule_files`/`ported_js_scripts` 更新为 535/533；`all_bundled_modules_compile_and_validate` 计数同步为 550/543。

200 项 Rust 测试、65 项 Node.js 测试、`cargo fmt --check`、Clippy（`-D warnings`）通过。未对上游站点发起真实请求。

## 阶段 3-C（第十九支）：KB Productions 多站点 Next.js（1 规则，约 107 站点）

单一 `scripts/stash_kbproductions.js` 手写自 `scrapers/KBProductions/KBProductions.py` 与 `KBProductions.yml`，覆盖约 107 个网络站点，声明 `media: ["url"]`、`performer: ["url"]`：

- 页面读取：`GET <url>` 后正则提取 `__NEXT_DATA__` 的 `props.pageProps`，支持 `content`（多数站点）与 `video`（NYSeed、MadBros）两种结构，以及 `#<related content id>` 片段在同次拍摄的 `related_scenes` 中定位。
- 场景字段：标题/日期（`/`→`-`）、去标签简介、`to_seconds` 时长、封面候选按扩展名挑选、标签、演员名称与头像、片商名（`studio_map` 映射；PurgatoryX 按 `Heaven`/`Hell` 子系列）。
- 演员字段：键名小写并合并 `fields` 对，姓名/头像/简介/生日/三围/眼色/种族/发色/身高（五种格式）/体重（lbs、kg、英制无单位）/国家（`guess_nationality`）/社交链接；性别归一。
- 站点处理：`tour_url` 改写 `tour_domain` 内站点主机；`NO_SITE_OF_THEIR_OWN` 子品牌用页面主机；`fix_url` 收尾改写遗留域名。内嵌上游 `studio_map`（128）/`NO_SITE_OF_THEIR_OWN`（18）/`tour_domain`（17）/`US_states` 两位码（51）/`demonyms`（346）。

夹具 `src/runner/tests/stash_kbproductions.rs`（8 项）：`content` 场景完整映射、`tour.` 主机抓取与片商回退、`#related` 片段选择、`video` 结构（缩略图主机识别 NYSeed）、演员统计全映射（含国家 `USA`、身高/体重换算、社交链接）、`girl.data` 回退与 `/girls` 路径、缺姓名抛错、外部主机拒绝。

已知限制（脚本头部与计划 §4.23 同步记录）：

- 无 group 资源，`playlist`/trailer 分组丢弃。
- `looks_like_image` magic-byte 嗅探与桥接层 UTF-8 文本模型不兼容，仅按扩展名接受封面。
- `follow_legacy_redirect` 依赖最终重定向 URL，桥接层不暴露，BareTwinks 旧链接不再改写。
- `torso_variant` 对图片 CDN 的 `HEAD` 探测丢弃，头像用回退缩略图。
- 场景演员 URL、`code`，及演员 `tags`/`penis_length`/`circumcised` 无模型字段丢弃。

`docs/stash-community-inventory.json` 补写 `implementation`，`ported_rule_files`/`ported_js_scripts` 更新为 536/534；`all_bundled_modules_compile_and_validate` 计数同步为 551/544。

208 项 Rust 测试、65 项 Node.js 测试、`cargo fmt --check`、Clippy（`-D warnings`）通过。未对上游站点发起真实请求。

## 阶段 3-C（第二十支）：AnalVids 三站点 HTML 与片段解析（1 规则）

单一 `scripts/stash_analvids.js` 手写自 `scrapers/AnalVids/AnalVids.py` 与 `AnalVids.yml`，覆盖 `analvids.com`/`pissvids.com`/`bustyworld.com`，声明 `media: ["url", "fragment"]`、`performer: ["url"]`：

- 场景：`//title` 按 `\s*([A-Z]{2,4}\d+\s*)?-\s*((Piss|Anal)Vids|BustyPornWorld)$` 去后缀、`bi-calendar3` 日期按 `2006-01-02` 解析、`text-mob-more` 简介（排除 `dots` span）空格拼接、`watch__title` 演员、`genres-list` 片商/标签（bustyworld 固定 `DDF Busty`）、`video/@data-poster` 封面绝对化。
- 演员：`//h1` 姓名、`/models/sex/<x>/` 归一性别枚举（未知留空）、`nationality` 国籍、`link[rel=canonical]` 链接（缺省回退输入 URL）、`model__left img` 头像。
- 片段：从标题/文件名去扩展名提取 `AB123` 番号 → `api/autocomplete/search?q=` → 要求首条 `type == "scene"` → 抓取其 `url` 页面，复用场景规则返回完整媒体记录。
- `manifest.domains` 为三个站点裸域与 `www.`（6 项），`default_enabled: false`、`category: "adult"`。

夹具 `src/runner/tests/stash_analvids.rs`（8 项）：场景完整映射、bustyworld 固定片商与标题后缀、片段经 autocomplete 抓取并校验请求顺序、非 `scene` 结果拒绝、无番号标题拒绝、演员页映射、外部主机拒绝、bustyworld 演员链接拒绝。

已知限制（脚本头部与计划 §4.24 同步记录）：

- 媒体模型无番号字段，上游 `Code` 丢弃；片商 `URLs`、场景演员 `URLs` 无对应字段丢弃（演员 URL 操作仍返回演员链接）。
- `media.fragment` 从场景页 `<title>` 重新派生标题，而非直接采用 autocomplete 项名称。
- 上游 `parseDate` 无法解析时返回空；本项目 `parse_date` 对非空且不匹配的值抛错，属统一约定。

`docs/stash-community-inventory.json` 补写 `implementation`，`ported_rule_files`/`ported_js_scripts` 更新为 537/535；`all_bundled_modules_compile_and_validate` 计数同步为 552/545。

216 项 Rust 测试、65 项 Node.js 测试、`cargo fmt --check`、Clippy（`-D warnings`）通过。未对上游站点发起真实请求。

## 阶段 3-C（第二十一支）：MilfVR 搜索与场景页（1 规则，4 站点）

单一 `scripts/stash_milfvr.js` 手写自 `scrapers/MilfVR/MilfVR.py` 与 `MilfVR.yml`，覆盖 `milfvr.com`/`wankzvr.com`/`tranzvr.com`/`brasilvr.com`，声明 `media: ["search", "url"]`：

- 搜索：`GET https://milfvr.com` 取 `csrfst` Cookie 复制为 `x-csrf-token` 与 `Cookie` 头（桥接层无 Cookie jar），随后查 `suggest.json?group=yes&q=`，仅保留 `icon == "movie"`，按 `-` 末段取场景号拼 `images.povr.com` 缩略图。
- 场景页：`detail__header h1` 标题、`link[rel=canonical]` 规范 URL、`detail__date` 按 `2 January, 2006` 解析、`detail__txt|more__body` 并集拼接简介、`tag-list__body` 标签、`detail__models` 演员、`og:image|photo-strip div[2]` 封面并按 6 条规则改写；片商按规范主机映射。
- `sceneByName` → `media.search`；`sceneByQueryFragment`（对给定 URL 抓取）→ `media.url`（片段输入无 URL 字段）。
- `manifest.domains` 为 4 站点裸域与 `www.`（8 项），`default_enabled: false`、`category: "adult"`。

夹具 `src/runner/tests/stash_milfvr.rs`（7 项）：搜索映射并断言 `x-csrf-token`/`Cookie`、首页无 Cookie 时仍搜索、空关键词不请求、场景页完整映射、兄弟站点片商与封面改写、缺标题抛错、外部主机拒绝。

已知限制（脚本头部与计划 §4.25 同步记录）：

- 媒体模型无番号字段，上游 `Code` 丢弃。
- 搜索依赖首页复制的 `csrfst` 令牌；缺省时按上游行为不带令牌继续。

`docs/stash-community-inventory.json` 补写 `implementation`，`ported_rule_files`/`ported_js_scripts` 更新为 538/536；`all_bundled_modules_compile_and_validate` 计数同步为 553/546。

223 项 Rust 测试、65 项 Node.js 测试、`cargo fmt --check`、Clippy（`-D warnings`）通过。未对上游站点发起真实请求。

## 阶段 3-C（第二十二支）：RealityLovers 引擎 API（1 规则，4 站点）

单一 `scripts/stash_realitylovers.js` 手写自 `scrapers/RealityLovers/RealityLovers.py` 与 `RealityLovers.yml`，覆盖 `realitylovers.com`/`playgirlstories.com`/`tsvirtuallovers.com`/`wearecrazy.com`，调用 `https://engine.<domain>/content/` JSON API，声明 `media: ["search", "url", "fragment"]` 与 `performer: ["url"]`：

- 场景 URL：`videoDetail?contentId=`；标题去尾部 `VR`、片商按域映射（`play girl stories` 双站点 URL 改写）、`categories` 加 `Virtual Reality`（`VOYEUR` 再加 `Non-POV`/`Voyeur`）、封面取 `mainImages[0].imgSrcSet` 首项改写文件名、`releaseDate`/`starring`/`contentId`（`catalog_number`）映射。
- 搜索：对每站点依次 `search?max=100000&page=0&pornstar=0&category=0&perspective=&sort=&s=`，`contents[]` 映射标题/URL/`released`（`Oct 15th 2026` 去序数后按 `Jan 2 2006` 解析）/演员/最宽 srcset 封面/简介。
- 片段：片段输入无 URL，跳过上游 `fragment.urls` 分支，按标题跨 4 站点搜索取精确匹配（否则首条）后回读 `videoDetail`。
- 演员：`actor?actorId=`；`tsvirtuallovers` 为 `transgender_female`，映射出生/国家/三围/身高/体重/简介/社交链接/最宽 srcset 头像。
- `manifest.domains` 为 4 站点裸域、`www.`、`engine.`（12 项），`default_enabled: false`、`category: "adult"`。

夹具 `src/runner/tests/stash_realitylovers.rs`（10 项）：场景记录映射并断言 `Referer`/`Cookie` 头、`VOYEUR` 追加标签、Play Girl Stories 改写片商与双 URL、跨站点搜索、片段按标题解析、片段无匹配抛错、演员档案、TS 站点性别、外部主机拒绝、缺失记录抛错。

已知限制（脚本头部与计划 §4.26 同步记录）：

- 上游 `is_valid_url` 用 HEAD 探测候选封面，CDN 主机不在 `manifest.domains` 内，故不迁移：场景封面用首个文件名改写，演员头像取 srcset 最宽项。
- `sceneByFragment` 的 `fragment.urls` 分支不迁移（片段输入不含 URL）。
- 演员标签无模型字段，丢弃；搜索行按摘要序列化会丢弃 credits 等详情字段。

`docs/stash-community-inventory.json` 补写 `implementation`，`ported_rule_files`/`ported_js_scripts` 更新为 539/537；`all_bundled_modules_compile_and_validate` 计数同步为 554/547。

233 项 Rust 测试、65 项 Node.js 测试、`cargo fmt --check`、Clippy（`-D warnings`）通过。未对上游站点发起真实请求。

## 阶段 3-C（第二十三支）：PremiumBukkake 游览页与免费站 JSON-LD（1 规则）

单一 `scripts/stash_premiumbukkake.js` 手写自 `scrapers/PremiumBukkake/PremiumBukkake.py` 与 `PremiumBukkake.yml`，声明 `media: ["url"]`：

- 从游览/成员/免费任一输入链接推导 tour/members/free 三条链接，免费页路径去掉 `-(first|second)-camera` 后缀。
- 游览页：`div.section.tour` 首区块取 `slide_title` 标题、`slide_text` 简介、`slide_avatar` 图（目录得 `PB_\d+` 番号并以 `0.jpg` 作封面）、`Posted` 日期（`January 2, 2006`）、`Categories:` 标签、`Pornstars:` 演员名。
- 免费站：`application/ld+json`（宽松解析）补齐简介/`uploadDate`/`thumbnailUrl`/`actor` 演员与场景类型标签，仅在游览页缺字段时回填。
- 游览页非 200 时容忍并继续；合并后无标题则抛错。`PB_\d+` 映射 `catalog_number`。
- `manifest.domains` 为 3 个输入主机与 `www.premiumbukkake.com`（4 项），`default_enabled: false`、`category: "adult"`。

夹具 `src/runner/tests/stash_premiumbukkake.rs`（6 项）：游览页完整映射（含 `User-Agent` 头断言与 `0.jpg` 封面）、成员链接推导兄弟链接、免费 JSON-LD 补齐缺失字段、`-(first|second)-camera` 剥离、缺标题抛错、外部主机拒绝。

已知限制（脚本头部与计划 §4.27 同步记录）：

- 游览页演员的逐人身高/三围/简介/头像不在媒体 cast 模型内，不抓取。
- 免费站 `uploadDate` 仅取日期部分。
- 游览页被拦截时若免费站也无标题则无法表示。

`docs/stash-community-inventory.json` 补写 `implementation`，`ported_rule_files`/`ported_js_scripts` 更新为 540/538；`all_bundled_modules_compile_and_validate` 计数同步为 555/548。

239 项 Rust 测试、65 项 Node.js 测试、`cargo fmt --check`、Clippy（`-D warnings`）通过。未对上游站点发起真实请求。

## 阶段 3-C（第二十四支）：NastyClub CSV 源与页面回退（1 规则）

单一 `scripts/stash_nastyclub.js` 手写自 `scrapers/NastyClub/NastyClub.py` 与 `NastyClub.yml`，声明 `media: ["search", "url", "fragment"]`：

- 抓取 `https://<domain>/api/feed` 的 CSV 源（10 字段），以最小 RFC-4180 解析（引号内逗号/换行/双引号转义）；所有域渲染全部场景，故按各频道 feed 中 `row.id` 是否存在判定频道（`bangvan.com`/`cuckold.xxx`/`homemade.xxx`/`mature.club`/`pickup.club`，优先输入链接主机）。
- 场景 URL：`nastyclub.com` 枢纽 feed 按 `/video/<slug>` 查行映射标题/简介/标签/演员/时长（秒）/日期（前 10 位）/封面/片商，规范 URL 落在解析出的频道域；feed 无命中时回退场景页（`tab-title`/`up_description`/`video#video-player @poster`/`up_starring a`）。
- 搜索：按标题相似度（Ratcliff/Obershelp 比率，重实现 `difflib.SequenceMatcher.ratio`）升序后反向取子串命中或相似度 > 0.5，至多 10 条。
- 片段：取相似度最高且 ≥ 0.9 的场景；片段输入无 URL，跳过上游 `fragment.urls` 分支。
- `manifest.domains` 为枢纽、`nasty.club` 与 5 个频道及 `www.` 变体，`default_enabled: false`、`category: "adult"`。

夹具 `src/runner/tests/stash_nastyclub.rs`（7 项）：CSV 场景映射（含引号内逗号断言与频道解析到规范 URL/片商层级）、输入主机频道优先、feed 缺失回退场景页（含多行简介与 `poster`/演员）、相似度搜索排序（排除低相关行）、片段按标题解析、片段无匹配抛错、外部主机拒绝。

已知限制（脚本头部与计划 §4.28 同步记录）：

- 上游 `cache_to_disk(ttl=600)` 依赖文件系统，改为单次调用内记忆化。
- `sceneByFragment` 的 `fragment.urls` 分支不迁移（片段输入不含 URL）。
- 相似度算法在标题长度远小于 200 时与 Python `autojunk` 等价。

`docs/stash-community-inventory.json` 补写 `implementation`，`ported_rule_files`/`ported_js_scripts` 更新为 541/539；`all_bundled_modules_compile_and_validate` 计数同步为 556/549。

246 项 Rust 测试、65 项 Node.js 测试、`cargo fmt --check`、Clippy（`-D warnings`）通过。未对上游站点发起真实请求。

## 阶段 3-C（第二十五支）：MarsMedia 共享 NATS 游览 JSON API（1 规则）

单一 `scripts/stash_marsmedia.js` 手写自 `scrapers/MarsMedia/MarsMedia.py` 与 `MarsMedia.yml`，声明 `media: ["search", "url", "fragment"]`、`gallery: ["url"]`、`performer: ["search", "url"]`：

- 共享 `https://nats.mygaycash.com/tour_api.php/content/*` JSON API，按 `x-nats-cms-area-id` 区分 11 个站点（`barebackcumpigs`/`barebackthathole`/`bearfilms`/`breedmeraw`/`bringmeaboy`/`bulldogpit`/`hairyandraw`/`hardbritlads`/`southernstrokes`/`touchthatboy`/`twinksinshorts`），并带 `x-nats-entity-decode: 1` 与固定 `x-nats-natscode`。
- 内容发现：`content/page` 取 `/videos`、`/models` 区块（`cms_block_id`），`/scene/:slug` 页存在则场景路由用 `scene` 否则 `video`；`content/config` 取 CDN 服务器；`content/sets`（`cms_set_ids`/`content_type`/`slug`/`text_search`）与 `content/data-values`（`name`/`slug`）检索。
- 场景：按 `cms_set_id` 映射标题/简介/`added_nice`（前 10 位）/最宽缩略图（`cdn` + `fileuri` + 签名）/分类+标签/`Models` 演员/`code`；片商取 `Studio` 值或站点默认名，属 `NETWORK_STUDIOS` 时追加 `Mars Media` 父级公司；规范 URL 为 `https://tour.<domain>.com/<scene|video>/<slug>`。
- URL 解析：`VidID=` / `/(video|scene)/<id|slug>` / 旧式 `/(tour/)?(updates|trailers)/<title>.html`（去站点前缀后按标题搜索）；图库 `/photo/<id|slug>`；演员 `/model/<slug>`。跨站点 `best_match` 优先同域结果。
- 片段：片段输入无 URL，跳过上游 `fragment.urls` 分支；因输入不含日期，标题精确匹配（上游另需日期一致）后返回。
- 图库：`id`=`cms_set_id`，封面/日期/片商/标签/演员齐全；演员档案映射姓名/规范 URL/`data_detail_values.preview["11"]` 头像。
- `manifest.domains` 为 NATS 主机与 11 站点的裸域、`www.`、`tour.` 变体，`default_enabled: false`、`category: "adult"`。

夹具 `src/runner/tests/stash_marsmedia.rs`（10 项）：按 `cms_set_id` 场景映射（断言 `x-nats-*` 头、最宽封面、双层片商、演员/标签/番号/日期）、旧式 `updates` 链接去前缀后搜索解析、媒体搜索、片段按标题解析、片段无匹配抛错、图库映射、演员 URL 映射、演员搜索、外部主机拒绝。

已知限制（脚本头部与计划 §4.29 同步记录）：

- 上游 `cache_to_disk` 装饰器依赖文件系统，改为单次调用内记忆化，无跨请求磁盘缓存。
- `sceneByFragment`/`performerByFragment` 的 `fragment.urls` 分支不迁移（片段输入不含 URL）；故场景片段仅按标题匹配、演员片段不提供（片段输入不含 `name`）。
- 上游 `ScrapedGallery` 无封面字段（仅记录日志）；本服务图库模型有 `image`，故保留封面。
- groupByURL 不在本服务范围内。

`docs/stash-community-inventory.json` 补写 `implementation`，`ported_rule_files`/`ported_js_scripts` 更新为 542/540；`all_bundled_modules_compile_and_validate` 计数同步为 557/550。

255 项 Rust 测试、65 项 Node.js 测试、`cargo fmt --check`、Clippy（`-D warnings`）通过。未对上游站点发起真实请求。

## 阶段 3-C（第二十六支）：BellesaPlus REST 视频 API（1 规则）

单一 `scripts/stash_bellesaplus.js` 手写自 `scrapers/BellesaPlus/BellesaPlus.py` 与 `BellesaPlus.yml`，声明 `media: ["url"]`：

- 解析 `/videos?/<数字>` 视频 ID，请求 `https://www.bellesa.co/api/rest/v1/videos/<id>`；响应取 `value` 或根对象。
- 仅接受 `access.plus == 1` 且 `access.bellesa != 1`，且 `content_provider[0].handle` 属于 6 个 Bellesa 原创系列；免费 bellesa.co 与转载片商直接报错。
- 场景映射：标题、`code`=`catalog_number`、`posted_on`（unix 秒→UTC `YYYY-MM-DD`）、`description`→简介、`image`→海报、`duration`→时长、`performers`→演员；片商为 `content_provider.name`，父级 `Bellesa` 作为第二家公司输出。
- 标签：32 条 `TAG_REPLACEMENTS`（映射后连字符转空格）与 14 条 `BAD_TAGS` 过滤，并剔除片商名与演员名。
- 高级视频返回 HTTP 402 Payment Required 但正文含元数据；沙箱 `allow_not_found` 现额外放行 402，故正文仍可读取（这是本支对 `src/runner.rs` 的唯一改动）。
- `manifest.domains` 为 `bellesa.co`/`bellesaplus.co` 及 `www.` 变体，`default_enabled: false`、`category: "adult"`。

夹具 `src/runner/tests/stash_bellesaplus.rs`（6 项）：场景映射（含标签替换/双片商/演员/番号/时长）、402 仍返回元数据、免费视频拒绝、非原创片商拒绝、URL 无 ID 报错、外部主机拒绝。

已知限制（脚本头部与计划 §4.30 同步记录）：

- 本服务媒体模型无 `urls` 列表，场景 URL 作为 `homepage`，数字 ID 作为 `catalog_number`。
- 片商父级 `Bellesa` 无模型字段，以第二家 `production_companies` 表示。
- 上游仅 `sceneByURL`，无搜索/片段/演员/图库能力，故仅声明 `media: ["url"]`。

`docs/stash-community-inventory.json` 补写 `implementation`，`ported_rule_files`/`ported_js_scripts` 更新为 543/541；`all_bundled_modules_compile_and_validate` 计数同步为 558/551。

261 项 Rust 测试、65 项 Node.js 测试、`cargo fmt --check`、Clippy（`-D warnings`）通过。未对上游站点发起真实请求。

## 阶段 3-C（第二十七支）：CathysCraving 会员站点场景页（1 规则）

单一 `scripts/stash_cathyscraving.js` 手写自 `scrapers/CathysCraving/CathysCraving.py` 与 `CathysCraving.yml`，声明 `media: ["url"]`：

- 场景页为会员专属，站点 Cookie 由共享的 `cookie_config_schema` 配置字段提供，`http()` 自动注入 `Cookie` 头；缺配置直接报错「需要配置 CathysCraving 站点 Cookie」。
- 标题位于 `/iframe-<n>.html` 子页：取首个含 `scene` 类的 `span` 与首个含 `title` 类的 `span`，以「: 」拼接。
- 发布日期仅在场景索引表：`SCENE INDEX` 链接→索引页→定位 `View Scene` 且 `href` 为当前 URL 的 `table` 行→`Added -` 后的 `<b>`，按 `01-02-2006` 解析；索引页取回失败仅省略日期；仅「When -」月度日期不可表示，故丢弃。
- 演员：`/girls+guys/` 链接（排除 `girls.html`），页名经 28 条 `PERFORMER_NAMES` 映射得到全名（如 `cathy`→Cathy Craving）。
- 标签：`keywords` 区中指向 `categories` 的链接。
- 番号从标题前缀 `Scene <n>:` 提取；简介取 `description` 的 `span`；片商固定为 `Cathy's Craving`。
- `manifest.domains` 为 `cathyscraving.com` 及 `www.`/`members.` 变体，`default_enabled: false`、`category: "adult"`。

夹具 `src/runner/tests/stash_cathyscraving.rs`（6 项）：场景映射（断言 `Cookie` 头、番号、拼接标题、日期、简介、片商、标签、双演员）、仅月度日期省略（`release_date` 为空）、索引页失败仍保留场景（日期为空）、缺 Cookie 配置报错、缺标题报错、外部主机拒绝。

已知限制（脚本头部与计划 §4.31 同步记录）：

- 本服务无二进制图像管线，故上游 data-URI 封面（本身需会员 Cookie）不嵌入、不输出。
- 上游 `When -` 仅到年月，媒体日期模型要求 `YYYY-MM-DD`，故丢弃，仅使用完整 `Added -` 日期。
- 上游 `sceneByQueryFragment` 依赖 `fragment.urls`，本服务片段输入不含该字段，故仅提供 `media.url`。

`docs/stash-community-inventory.json` 补写 `implementation`，`ported_rule_files`/`ported_js_scripts` 更新为 544/542；`all_bundled_modules_compile_and_validate` 计数同步为 559/552。

267 项 Rust 测试、65 项 Node.js 测试、`cargo fmt --check`、Clippy（`-D warnings`）通过。未对上游站点发起真实请求。

## 阶段 3-C（第二十八支）：ExploitedTeens 会员站点场景页（1 规则）

单一 `scripts/stash_exploitedteens.js` 手写自 `scrapers/ExploitedTeens/ExploitedTeens.py` 与 `ExploitedTeens.yml`，声明 `media: ["url"]`：

- 场景页为会员专属，整段 `Cookie` 头由共享 `cookie_config_schema` 配置字段提供并经 `http()` 注入；与上游一致要求同时含 `setup1_PSLOGIN` 与 `eteens` 两个 Cookie，缺失即报错。
- 规范 URL 取 `link[rel=canonical]`，无则用输入 URL；标题取 `video-details` 内首个 `<h1>`，缺失即报错。
- 发布日期仅出现在会员搜索结果页：以标题查询 `https://members.exploitedteens.com/?s=`，在 `article.type-video` 中找到首个链接指向当前场景的条目，读取 `.date` 并按 `January 2, 2006` 解析；搜索失败或无匹配仅省略日期。
- 简介取 `video-details` 下 `post-entry` 的全部文本；演员由标题按 `&` 拆分并去除 `Returns`；标签含 `talent-value` 内 `Age` 的两位年龄（18–99，去重为「N Year Old Woman」）、`a[rel=tag]` 经 `TAG_MAP` 重命名，并追加 `Members Only`。
- 封面取 `video-js` 的 `poster`；番号取 `video-js` 首个 `source` 路径文件名去扩展名；片商固定为 `Exploited Teens`。
- `manifest.domains` 为 `exploitedteens.com` 及 `www.`/`members.` 变体，`default_enabled: false`、`category: "adult"`。

夹具 `src/runner/tests/stash_exploitedteens.rs`（5 项）：场景映射（断言 `Cookie` 头、番号、日期、简介、封面、年龄/标签映射/`Members Only`、按 `&` 拆分的演员）、搜索无匹配仅丢日期、缺必要 Cookie 报错、缺标题报错、外部主机拒绝。

已知限制（脚本头部与计划 §4.32 同步记录）：

- 上游下载 poster 并以 base64 data URI 内嵌以绕过会员校验；本服务只能返回 URL，故 `poster_path` 保留原始 poster URL（其本身仍需会员 Cookie 才能加载）。
- 上游 `sceneByQueryFragment` 读取 `args["url"]`；本服务片段输入不含 URL，故仅提供 `media.url`。
- 共享 Cookie 配置按 `name=value; ...` 整段提供；不再支持上游「仅填 cookie 值」的简写。

`docs/stash-community-inventory.json` 补写 `implementation`，`ported_rule_files`/`ported_js_scripts` 更新为 545/543；`all_bundled_modules_compile_and_validate` 计数同步为 560/553。

272 项 Rust 测试、65 项 Node.js 测试、`cargo fmt --check`、Clippy（`-D warnings`）通过。未对上游站点发起真实请求。

## 阶段 3-C（第二十九支）：GloryHoleSwallowMembers 会员站点场景页（1 规则）

单一 `scripts/stash_gloryholeswallowmembers.js` 手写自 `scrapers/GloryHoleSwallowMembers/GloryHoleSwallowMembers.py` 与 `GloryHoleSwallowMembers.yml`，声明 `media: ["url"]`：

- 场景页为会员专属，整段 `Cookie` 头由共享 `cookie_config_schema` 配置字段提供并经 `http()` 注入，并追加 `; warn=true`（与上游一致）；缺配置直接报错。
- 标题取 `meta[property=og:title]`，回退 `div.objectInfo` 的 `<h1>`；含 `VIP\d?` 时追加标签 `Bonus Scenes`。
- 日期取 `Released` 的 `<span>`；若最早的非回复评论日期比名义发布日早 4 天以上，或缺失发布日，则改用评论日期并追加 `Estimated Date` 标签。
- 简介取 `objectInfo/content` 下各 `<p>` 以空行拼接；标签取 `Tags` 段落链接并附加上述派生标签。
- 封面来自内联脚本的 `useimage = "..."`，`/members/` 映射为 `/tour/`（gloryholeswallow/cumclinic）或 `/`（其它），再以页面 `<base>` 解析为绝对 URL；番号取各下载链接文件名的公共前缀（去 `.mp4` 与尾随 `_`）。
- 片商按域映射（`cumpsters`/`gloryholeswallow`/`spytug`/`cumclinic`）。
- `manifest.domains` 为两站点的裸域、`www.`、`members.` 变体，`default_enabled: false`、`category: "adult"`。

夹具 `src/runner/tests/stash_gloryholeswallowmembers.rs`（7 项）：场景映射（断言 `Cookie` 头含 `; warn=true`、番号公共前缀、日期、简介、`/tour/` 封面、片商、标签含 `Bonus Scenes`）、更早评论日期覆盖发布日并标 `Estimated Date`、缺发布日改用评论日期、`cumpsters` 片商与 `/` 封面路径、缺 Cookie 报错、缺标题报错、外部主机拒绝。

已知限制（脚本头部与计划 §4.33 同步记录）：

- 上游无 Cookie 时以「不可重定向的 HEAD」探测假定公开 URL，只返回该 URL 或 `Members Only` 标签；沙箱会跟随同源重定向，无法忠实复现该探测，故本移植要求会员 Cookie 并始终返回完整场景元数据。
- 因此不再输出 `Members Only` 与额外公开 URL 字段。

`docs/stash-community-inventory.json` 补写 `implementation`，`ported_rule_files`/`ported_js_scripts` 更新为 546/544；`all_bundled_modules_compile_and_validate` 计数同步为 561/554。

279 项 Rust 测试、65 项 Node.js 测试、`cargo fmt --check`、Clippy（`-D warnings`）通过。未对上游站点发起真实请求。

## 阶段 3-C（第三十支）：Tokyohot 场景页（声明式 URL + 片段番号搜索，1 规则）

单一 `scripts/stash_tokyohot.js` 手写自 `scrapers/Tokyohot/Tokyohot.yml`（声明式 `sceneByURL`）与 `scrapers/Tokyohot/Tokyohot.py`（`sceneByFragment`），声明 `media: ["url", "fragment"]`：

- `media.url` 按主机分派：
  - 公开 `tokyo-hot.com`/`www`：声明式 XPath。标题 `//div[@class="pagetitle"]/h2/text()`；简介 `//div[@class="sentence"]//text()`（`clean()` 解码 `&amp;`/`&quot;`/`&#039;` 等实体）；日期 `$movieinfo/dd[$tagexists+5]/text()`（`$movieinfo`=`//div[@class="infowrapper"]/dl[@class="info"]`，`$tagexists`=`count(.../dt[text()="Tags"])`），按 `2006/01/02` 解析；演员 `$movieinfo/dd[1]/a/text()`；封面 `//li[@class="package"]/a[1]/@href` 经 `absolute` 解析。`id` 取 URL `/product/<id>` 段。
  - `my.` 会员页：Python `ScenePage` 结构。标题 `div.pagetitle`；片商取 `infowrapper` 内首个含 `vendor` 的 `<a>` 文本；标签取含 `type=play` 的链接；演员取含 `cast` 的链接，逐个抓取演员页取 `div.pagetitle.mb0` 姓名与 `div#profile img/@src` 头像作为 `profile_path`；简介 `div.sentence` 全文；日期遍历 `infowrapper//dd` 以 `(\d{4})/(\d{2})/(\d{2})` 提取；封面 `//video/@poster`。
- `media.fragment`：标题转为小写并将空白替换为 `_`，按 4 条正则（多段 N `(n\d{4})\D*_\D{2}(\d)\S*`、单段 N/K/KB）提取番号（多段附分段号），GET `my.tokyo-hot.com/product/?q=<code>`，取首个 `<a class="rm">` 的 `href` 拼为场景 URL 再解析；标题为 `番号[ - Part N][ - 页面标题]`。无番号或无结果均报错。
- 片商→`production_companies` 单条；标签→`genres`；演员→`credits.cast`（仅姓名与 `profile_path`）。
- `manifest.domains` = `tokyo-hot.com`/`www.tokyo-hot.com`/`my.tokyo-hot.com`，`default_enabled: false`、`category: "adult"`。

夹具 `src/runner/tests/stash_tokyohot.rs`（8 项）：公开页映射、含 `Tags` dt 时日期偏移到 `dd[6]`、`my.` 页映射（演员页补名+头像、片商、双标签、日期、封面）、片段单段 N、片段多段带 `Part N`、无番号报错、搜索无结果报错、外部主机拒绝。

已知限制（脚本头部与计划 §4.34 同步记录）：

- 封面与演员头像不作 base64 内嵌（fetch 桥返回文本而非二进制），改为保留原始图片 URL。
- 演员身高/体重/三围上游会解析进演员 JSON，但场景 `cast` 无对应字段，故丢弃。
- 上游 `requests.get(verify=False)` 的不校验证书语义在桥层面无意义（始终校验证书）。

`docs/stash-community-inventory.json` 补写 `implementation`，`ported_rule_files`/`ported_js_scripts` 更新为 547/545；`all_bundled_modules_compile_and_validate` 计数同步为 562/555。

287 项 Rust 测试、65 项 Node.js 测试、`cargo fmt --check`、Clippy（`-D warnings`）通过。未对上游站点发起真实请求。

## 阶段 3-C（第三十一支）：PornoLab 论坛帖场景页（bs4 兄弟节点遍历，1 规则）

单一 `scripts/stash_pornolab.js` 手写自 `scrapers/PornoLab/pornolab.yml`（`sceneByURL`）与 `scrapers/PornoLab/pornolab.py`（bs4 `Parser`），声明 `media: ["url"]`：

- 仅 `pornolab.net`/`www` 论坛帖；页面须含 `div.post-user-message`（否则报错），其内 HTML 在解析前先按 `div.sp-wrap`（剧透）与 `span.post-hr`（分隔线）的 `element.html()` 子串原地移除，等价于 bs4 的 `decompose()`。
- 字段一律以 `<span class="post-b">标签[:]</span>` 为锚点，取 `following-sibling::node()` 后在 JS 中复刻 bs4 `get_field_text`：以紧邻节点文本为种子，再追加后续 **元素** 兄弟（遇到 `post-b`/`post-br` 的 `<span>` 停止），`trim` 后去前导 `:`；标签无冒号时回退到第 2/第 3 个兄弟节点文本。标题标签 `Название ролика`、片商 `Студия`、番号 `Студийный код фильма`、导演 `Режиссер`、标签 `Жанр`、演员 `В ролях`（缺失时退回 `Имя актрисы`）。
- 标题：优先标题字段（去 `[...]`、`(...)`、`/...` 后缀）；其次 `div.post-align > span` 首行；再次帖内首个 `<span>`；最后 `h1.maintitle`。均缺失则报错。
- 简介：以 `starts-with(., "Описание")` 的 `post-b` 标签为界，收集其 `following-sibling::node()` 的文本（遇下一个 `post-b`/`post-br` 停止），去前导 `:`。
- 演员：以 `[,&](?=[^()]*(?:\(|$))` 切分（括号内逗号/& 不切），再全局删除 `(...)` 别名后取姓名；姓名→`credits.cast`。
- 标签 `Жанр` 逗号切分→`genres`；片商→`production_companies` 单条；导演→`credits.crew`（`job: Director`）；封面 `var.postImg@title` 经 `absolute` 解析→`poster_path`；番号→`catalog_number`（缺省时 `id` 取源 URL）。
- `manifest.domains` = `pornolab.net`/`www.pornolab.net`，`default_enabled: false`、`category: "adult"`。

夹具 `src/runner/tests/stash_pornolab.rs`（7 项）：完整字段映射（标题清洗、片商、番号、导演、双标签、括号别名演员 `Alice`/`Bob`/`Carol`、剧透被剔除后的简介、海报）、`Имя актрисы` 单演员、`post-align` 标题回退、`h1.maintitle` 标题回退、无标题报错、非帖子页报错、外部主机拒绝。

已知限制（脚本头部与计划 §4.35 同步记录）：

- `sceneByFragment` 需 `args["urls"]`（在论坛帖 URL 中匹配域名再抓取），本服务的片段输入不含 URL，故不迁移（在其输入下上游亦必然失败）。
- `groupByURL` 为 group 资源，本服务不建模。
- `Подсайт и сайт`（`get_urls`）与演员别名/性别、`get_date`/`get_duration` 在场景模型上无对应字段（上游 `parse_scene` 亦未输出日期），全部丢弃。
- bs4 兄弟游走以单次 XPath `following-sibling::node()` + JS 拼接近似；元素紧随标签而后无文本节点时的「元素文本重复累加」行为与上游一致（瑕疵同源），但嵌套边界标签在行内元素内的识别未单独复现。

`docs/stash-community-inventory.json` 补写 `implementation`，`ported_rule_files`/`ported_js_scripts` 更新为 548/546；`all_bundled_modules_compile_and_validate` 计数同步为 563/556。

294 项 Rust 测试、65 项 Node.js 测试、`cargo fmt --check`、Clippy（`-D warnings`）通过。未对上游站点发起真实请求。

## 阶段 3-C（第三十二支）：IFeelMyself 场景/演员（声明式 XPath + Python 文件号检索，1 规则）

单一 `scripts/stash_ifeelmyself.js` 手写自 `scrapers/IFeelMyself/IFeelMyself.yml`（声明式 `sceneByURL`/`sceneByName`/`sceneByQueryFragment`/`performerByName`）与 `scrapers/IFeelMyself/IFeelMyself.py`（`sceneByFragment` 文件名检索），声明 `media: ["search", "url", "fragment"]` 与 `performer: ["search"]`：

- 站点 `ifeelmyself.com`/`www`；场景为 `table.ppss-scene`（缺失则报错）。`media.url` 命中封面 URL（`/(\d+)/([fFmM]\d+)-\d+[a-z]*\.jpg`）时改写为 `public/main.php?page=flash_player&out=bkg&media_id=<media_id>&artist_id=<artist>` 播放页再抓取。
- 场景字段：标题 `entryHeading a[1]`、演员 `entryHeading a[2]`（`_`→空格）、日期 `blog-title-right`/`entryDatestamp`（`02 Jan 2006`）、简介 `td.blog_wide_new_text`/`entryBlurb`（`clean`）、标签 `span.tags-list-item-tag`；媒体/艺人 id 由封面路径 `/(\d+)/([fm]\d+)-\d+/` 解析（回退 `div#player__<media>-<artist>`），据此合成 `flash_player` 播放页作为 `id`；片商固定 `I Feel Myself`。标题/简介复刻上游 `utf8AsCp1252`：按 Windows-1252 高位表把字符还原为字节后 `decodeURIComponent` 重解 UTF-8。
- `media.search`：`quick_search&view_by=news&keyword=` 结果按 `data-scene-id` 去重，跳过含 `img.blog-photo-preview` 的相册行，返回摘要（id 取播放页或封面）。
- `media.fragment`：从 `filename`/`title` 匹配文件号 `[fm]\d{3,5}-\d+`，按艺人 id 作为关键词分页检索（`offset` 每次 +10，上限 300），比对封面尾部 `/<artist>-<index>[a-z]*\.jpg` 定位场景；无文件号或无匹配则报错。
- `performer.search`：取 `entryHeading a[2]` 姓名去重，`artist_id=f/m` 前缀判性别（female/male），头像 `bcdn.ifeelmyself.com/artists/<id>.jpg`。
- `manifest.domains` = `ifeelmyself.com`/`www.ifeelmyself.com`，`default_enabled: false`、`category: "adult"`。

夹具 `src/runner/tests/stash_ifeelmyself.rs`（8 项）：场景完整映射（标题/日期/简介/标签/片商/播放页 `id`/演员）、封面 URL 改写为播放页、搜索按 `data-scene-id` 去重并跳过相册预览行、片段按文件号分页找回、无文件号报错、演员搜索（`Jane Doe` female / `John Doe` male 与头像）、空页报错、外部主机拒绝。

已知限制（脚本头部与计划 §4.36 同步记录）：

- 上游 `sceneByFragment` 读取 `fragment["urls"]`/`fragment["files"]`，本服务片段输入仅含 `title`/`catalog_number`/`filename`/`fingerprint`，故仅按标题/文件名检索（已记录）。
- `sceneByQueryFragment` 在片段负载中看不到 URL，故仅文件号路径接入 `media.fragment`，封面 URL 改写仅在 `media.url` 内生效。
- 场景/演员 `urls` 列表收敛为单一 `homepage`/演员简介 `id`；cast 条目上的场景简介 URL 无模型字段，丢弃。
- `groupByURL` 为 group 资源，本服务不建模。

`docs/stash-community-inventory.json` 补写 `implementation`，`ported_rule_files`/`ported_js_scripts` 更新为 549/547；`all_bundled_modules_compile_and_validate` 计数同步为 564/557。

302 项 Rust 测试、65 项 Node.js 测试、`cargo fmt --check`、Clippy（`-D warnings`）通过。未对上游站点发起真实请求。

## 阶段 3-C（第三十三支）：FantiaJp 帖子（CSRF + Session Cookie 重放，1 规则）

单一 `scripts/stash_fantiajp.js` 手写自 `scrapers/FantiaJp/FantiaJp.yml`（`sceneByURL`/`galleryByURL`）与 `scrapers/FantiaJp/FantiaJp.py`，声明 `media: ["url"]` 与 `gallery: ["url"]`：

- `requests.Session` 的 Cookie 保存以读取首页 `set-cookie` 头并在 API 调用中经 `Cookie` 头重放复刻；同时从首页 `meta[name='csrf-token']` 取 `X-CSRF-Token`，附 `X-Requested-With: XMLHttpRequest`，UA 固定为上游 Chrome 串。
- 输入须命中 `/posts/<id>`（缺失则报错）；`GET api/v1/posts/<id>` 取 `post`（缺失则报错）。
- 场景：标题 `title`、简介 `comment`、封面 `thumb_micro` 去 `micro_`、日期 `posted_at`（RFC 1123，固定字段正则取日历日期）、标签 `tags`、演员 `fanclub.creator_name`（头像 `fanclub.user.image.large`，`/images/fallback/` 默认图丢弃）；片商 `fanclub.name`，父级 `Fantia` 因模型无字段丢弃。
- 图库复用同一次帖子请求，映射标题/简介/封面/日期/片商（纯字符串）/标签与演员链接。
- `manifest.domains` = `fantia.jp`/`www.fantia.jp`，`default_enabled: false`、`category: "adult"`。

夹具 `src/runner/tests/stash_fantiajp.rs`（5 项）：场景完整映射（含首页与 API 两次请求的 `User-Agent`/`X-CSRF-Token`/`X-Requested-With`/`Cookie` 断言、标题去空白、封面去 `micro_`、RFC 1123 日期、标签、演员头像、片商）、图库映射、缺帖子 ID 报错、API 无 `post` 报错、外部主机拒绝。

已知限制（脚本头部与计划 §4.37 同步记录）：

- 片商父级 `Fantia` 无对应模型字段，丢弃。
- 演员 `images` 列表收敛为单张头像；`/images/fallback/` 默认图剔除。
- `posted_at` 以固定字段正则解析，不做时区换算，保留源时间戳的日历日期。
- 上游未声明搜索/片段入口，故仅实现 `media.url` 与 `gallery.url`。

`docs/stash-community-inventory.json` 补写 `implementation`，`ported_rule_files`/`ported_js_scripts` 更新为 550/548；`all_bundled_modules_compile_and_validate` 计数同步为 565/558。

307 项 Rust 测试、65 项 Node.js 测试、`cargo fmt --check`、Clippy（`-D warnings`）通过。未对上游站点发起真实请求。

## 阶段 3-C（第三十四支）：AEBN 电影/章节与演员（静态 Cookie + 声明式演员，1 规则）

单一 `scripts/stash_aebn.js` 手写自 `scrapers/AEBN/AEBN.yml`（声明式 `performerByURL` 与 `groupByURL`）与 `scrapers/AEBN/AEBN.py`（`sceneByURL`），声明 `media: ["url"]` 与 `performer: ["url"]`：

- 上游 `requests.Session` 的静态 `ageGated=true` Cookie 改为显式 `Cookie` 请求头。
- `movie_page_url` 归一化：`aebn.com` 且路径含 `/movies/` 时去片段；ManSurfer 式 `?movieId=&genreId=` 依据 `genreId`（101→straight、102→gay，缺省 straight）分发到 `https://<genre>.aebn.com/<genre>/movies/<id>`；否则报错。
- 场景页（电影）：标题 `dts-section-page-heading-title`、简介 `dts-section-page-detail-description-body`、时长（`Running Time` 的 `HH:MM:SS`→秒）、类别标签、`dts-modal-boxcover-front` 封面绝对化、演员（`dts-movie-star-wrapper` 名称）、导演（→`credits.crew`，job `Director`）、片商（去尾逗号）。
- 片段章节：`#scene-N` 按 `id`、`#rl_N` 按 `section[starts-with(@id,"scene-")]` 序号（1 起）匹配；标题取章节封面 `alt`，缺失时「电影名, 章节名」；时长、标签（章节标签 + 电影类别）、封面（去查询串取全分辨率），`homepage` 为 `canonical#<section id>`。
- 演员：姓名、性别（`TS`→`transgender_female`，其余按模型枚举清洗）、`link[rel=canonical]` 与 Twitter 链接、生日（`Jan 2, 2006`）、身高/体重（取括号内 cm/kg）、种族（`White`→`Caucasian`）、眼色/发色、简介、头像（`//`→`https://` 去查询串）。
- `manifest.domains` = `aebn.com`/`www.aebn.com`/`gay.aebn.com`/`straight.aebn.com`/`mansurfer.tv`/`www.mansurfer.tv`，`default_enabled: false`、`category: "adult"`。

夹具 `src/runner/tests/stash_aebn.rs`（6 项）：电影页完整映射（含 `Cookie: ageGated=true` 头断言、时长换算、类别去重、片商去尾逗号、导演 crew）、`#scene-N` 章节映射（标题/时长/标签合并/封面去查询串/`homepage` 带片段）、ManSurfer `movieId`/`genreId` 分发到 `gay.aebn.com`、演员页映射（`TS` 性别、`White`→`Caucasian`、birthdate、cm/kg、头像去查询串、链接并集）、缺失页面（404）报错、外部主机拒绝。

已知限制（脚本头部与计划 §4.38 同步记录）：

- `groupByURL`（group 资源）不迁移。
- `production_date` 子请求（`m.aebn.net/movie/2257/<id>`）无对应模型字段，不执行；场景 `date` 取发行日期。
- Cast 条目上游携带演员 URL，但 Cast 模型无 URL 字段，仅保留姓名；片段 `groups` 同理丢弃。
- 非标准演员性别/种族值按模型枚举清洗或丢弃。

`docs/stash-community-inventory.json` 补写 `implementation`，`ported_rule_files`/`ported_js_scripts` 更新为 551/549；`all_bundled_modules_compile_and_validate` 计数同步为 566/559。

313 项 Rust 测试、65 项 Node.js 测试、`cargo fmt --check`、Clippy（`-D warnings`）通过。未对上游站点发起真实请求。

## 阶段 2（声明式补充支 C-35）：丢弃 `Groups` 后再转换 17 份场景规则

`tools/stash_convert.rb` 新增：在解析出场景字段后先 `scene.reject { |key, _| key == "Groups" }`，把上游场景 `Groups`（group 资源，本项目不建模）在生成时直接丢弃，而不再因此中止整份规则。由此从固定提交（`1564334cf827c97e9d5c0a247823b6eedac444ca`）新生成 17 份 `scrapeXPath` 场景规则：

- AdultEmpireCash、DorcelClub、DorcelVision、FreeOnesCommunity、Gasm、GapeAndFist、GayNetwork、GirlsAndStuds、GirlsRimming、HotMovies、LethalPass、LucasEntertainment、TesteDeFudelidade、TitanMen、TreasureIslandMedia、VRLatina、Sexuria。
- 均 `default_enabled: false`、`category: "adult"`，能力取上游实际生成的 `url`/`fragment`；生成脚本仅导入 `@media/core`，头部记录上游路径、提交与 sha256。

三份规则因核心 `replace` 基于 `RegExp` 无法支持 Python 命名分组语法 `(?P<name>`（上游 `go_replace` 只翻译 `${1}` 形式），生成后会在运行期抛错，故未纳入：`CarnalPlus`、`XConfessions`、`Hanime`。`TheBattleForEarth.yml` 仍因无效 `span[...]text()` 选择器排除。

夹具 `src/runner/tests/stash_declarative_batch2.rs`（3 项）：

- `dorcelclub_scene_maps_and_ignores_groups`：`og:title`/`og:description`、`publish_date`（`March 05, 2021`→`2021-03-05`）、封面 `crop` 后缀裁剪、固定片商 `Dorcel Club`、演员与导演 `credits.crew`；`Groups`（`span.movie` 分组）被忽略。
- `girlsrimming_scene_maps_with_variables`：`$details` 变量替换、`time@datetime` 去 `T`、多段简介合并、`wlgr-tags`→genres、演员列表。
- `lethalpass_scene_maps_source_studio_and_date`：`$source` 图片 `alt` 取片商 `Lethal Pass`、`Added 5 January 2020` 按 `2 January 2006` 解析为 `2020-01-05`、演员与标签。

`docs/stash-community-inventory.json` 补写 17 份规则的 `implementation`，`ported_rule_files`/`ported_js_scripts` 更新为 568/566；`all_bundled_modules_compile_and_validate` 计数同步为 583/576（其中 `stash_*.js` 565 个）。

316 项 Rust 测试、65 项 Node.js 测试、`cargo fmt --check`、Clippy（`-D warnings`）通过。未对上游站点发起真实请求。

## 阶段 2（声明式补充支 C-36）：剩余可转换场景规则 + 全局替换修正

在 C-35 之后对全部未迁移声明式规则重跑转换器，仍有 6 份可纯声明式转换的场景规则（其余多为演员/图库/图片/group 节点或 `missing Title` 等不在此子集内）。本批：

- 生成 AdultEmpire、GayAdultEmpire、LordAardvark、Private、StripzVR、HStream 六份场景脚本：前五份 `scrapeXPath`，StripzVR 为 `scrapeJson`；AdultEmpire/GayAdultEmpire 的 `/clip` 与整页双分支、Private 的 `sceneScraper`/`siteScraper` 双分支按 `accept` 分派；LordAardvark/HStream 另生成 `fragment` 入口（HStream 用上游文件名归一链把 `{filename}` 转为 `hentai/<slug>`）。
- 这些规则同时持有的演员/图库/group 入口**不在本批**：转换器仍只转换 `scene` 节点。
- 修正转换器以内联 `new RegExp(rule.regex, "u")` 处理 `queryURLReplace` 的非全局缺陷，改为 `"gu"`，对齐 Go `regexp.ReplaceAllString`。HStream 的多空格归一（`\s`→`-`）与 `0+(\d)` 去前导零依赖此语义，旧实现只替换首个匹配。

夹具 `src/runner/tests/stash_declarative_batch3.rs`（3 项）：

- `adultempire_scene_maps_broad_xpath_fields`：整页分支（标题/`Show More` 修剪简介/`Released` 日期/`data-href` 封面/演员/类别/导演 `credits.crew`/片商）。
- `stripzvr_json_decodes_entities_and_strips_tour_suffix`：WP `_embed=up` JSON（`og_title`/`og_description`/`date_gmt`/`og_image`/`og_site_name`），`javascript` 步骤解码 `&amp;` 并剥离 ` - Tour`，`slug` 入 `id`、输入 URL 作 `homepage`。
- `hstream_fragment_resolves_filename_to_page`：`Nozoki Kanojo - 01 [...]mkv` 经全链替换得到 `https://hstream.moe/hentai/Nozoki-Kanojo-1` 后解析标题/简介/日期/封面/`Genres` 标签（`___Hentai` 追加）/片商。

`docs/stash-community-inventory.json` 补写 6 份规则的 `implementation`，`ported_rule_files`/`ported_js_scripts` 更新为 574/572；`all_bundled_modules_compile_and_validate` 计数同步为 589/582。

319 项 Rust 测试、65 项 Node.js 测试、`cargo fmt --check`、Clippy（`-D warnings`）通过。未对上游站点发起真实请求。

## 阶段 2（声明式补充支 C-37）：转换器命名分组/内联标志/无效 XPath 修复 + 解锁 31 份规则

C-36 之后剩余的声明式规则中，一批场景规则因三类转换器缺陷被排除：Go/Python 命名分组正则、Go 内联标志、以及上游 XPath 拼写错误。本批修复这三类缺陷并据此解锁规则：

- **命名分组**：`translate_named_groups` 把 `(?P<name>...)` 改写为 JS `(?<name>...)`，并把替换串中的 `$name`/`${name}` 改写为 `$<name>`。此前 `new RegExp` 遇到 `(?P<` 直接抛错。
- **内联标志**：`strip_inline_flags` 把 `(?i)`/`(?s)`/`(?im...)` 从模式中提取为 `flags`；`core.replace` 与生成脚本模板统一按 `new RegExp(regex, "gu" + flags.replace(/[gu]/g, ""))` 应用，对齐 Go/RE2 的 `(?i)` 大小写不敏感与 `(?s)` 点匹配换行。
- **无效 XPath**：`repair_xpath` 把上游 `span[...]text()`（缺 `/`）修正为 `span[...]/text()`；在 `resolve_variables`、`field_spec`（字符串与哈希两种）以及 `substitute_fields` 处统一应用。

据此新转换 31 份纯 `scrapeXPath` 场景规则（AmateurAllure/ARX/Bang/BluMedia/CarnalPlus/FuckPassVR/Grooby/JoyBear/JulesJordan/MatureNL/Nubiles/OnlyTarts/OopsFamily/POVR/PinkoClub/PuffyNetwork/RawFuckClub/RimTeens/SexMex/TGirlNetwork/TeenDreams/TeenMegaWorld/TheBattleForEarth/TheNude/VRBangers/VirtualTaboo/Data18/Hanime/XSinsVR/JavHD/XConfessions），并将此前因同类缺陷失效的 37 份已生成脚本随转换器修正重新生成。

夹具 `src/runner/tests/stash_declarative_batch4.rs`（7 项）：

- `bang_scene_maps_meta_and_series_or_studio_variables`：`og:*` 元数据、`$title` 变量、封面 `_abc123` 去前缀、片商。
- `vrbangers_fragment_uses_inline_flag_and_named_quality_suffix`：文件名片段经 `(?s)`/命名后缀归一解析到 URL，日期/片商 map。
- `pinkoclub_reorders_date_with_dotall_flag_and_maps_director_away`：`(?s)` 跨行取 `DD/MM/YYYY` 重排，导演映射到 `credits.crew`。
- `onlytarts_strips_bullet_and_resolves_code_and_cast`：`•` 前缀裁剪、片段番号 `987`、`2 January, 2006` 日期。
- `thirdrockent_joins_cross_host_image_with_named_groups`：`(?<domain>)`/`(?<path>)` 跨主机拼接封面。
- `javhd_tour_branch_maps_style_image_and_studio_map`：游览分支 `@style` 正则取 `url(...jpg)`、`© YYYY ` 剥离后片商 map（HeyMILF→Hey Milf）。
- `xconfessions_parses_nuxt_script_and_joins_synopses`：`window.__NUXT` 脚本经命名分组取 short/full 简介（`\n\n` 由 scalar 折叠为空格）、日期、封面、演员、导演、标签。

`src/runtime/core.test.mjs` 新增 `replace honours Go-derived flags and named groups`，覆盖 `flags:"s"`、`flags:"i"` 与 `(?<domain>)`/`$<domain>` 替换。

`docs/stash-community-inventory.json` 补写 31 份规则的 `implementation`（含 `JavHD`、`XConfessions`），`ported_rule_files`/`ported_js_scripts` 更新为 605/603；`all_bundled_modules_compile_and_validate` 计数同步为 620/613。

326 项 Rust 测试、66 项 Node.js 测试、`cargo fmt --check`、Clippy（`-D warnings`）通过。未对上游站点发起真实请求。

## 前端实时搜索（WebSocket）与同步双模式

原前端只走同步 `GET /search`：所有来源完成后一次性返回，聚合搜索来源多时首屏等待明显。本批新增 WebSocket 实时搜索，来源完成即推送，并保留同步模式作为回退。

后端（`src/api.rs`）：

- 新增 `GET /ws/search` 与别名 `/api/v1/ws/search`（`WebSocketUpgrade`）。升级前复用抽出的 `plan_search`（参数、来源可用性、`source_budget`、`script_errors` 校验），校验失败按普通 HTTP `ApiError` 返回，不建立连接。
- `run_search_ws` 用 `JoinSet` 并发调用各来源，每个来源完成即推送一帧 `{"type":"source", source, version, weight, elapsed_ms, count, error, results}`；全部完成后按同步规则排序（指定来源保留原始顺序，否则 `aggregate_order` 名称匹配度 + 权重），推送 `{"type":"done", page, returned_results, results, sources, script_errors, all_failed}` 后 `Close`。
- 同步 `search_for` 重构为共享 `plan_search` + `aggregate_order`，行为与返回结构不变。

前端（`frontend/`）：

- `model.mjs` 构造函数新增 `socketFactory` 参数；`draft.mode` 由 `?mode=sync` 解析，默认 `ws`；`setMode`/`wsSearchSupported`；`search()` 在媒体资源、socket 可用且非同步时走 `searchWs`，否则维持同步 `fetch`；`searchWs` 逐帧累积 `source` 结果、在 `done` 定稿并处理 `all_failed`/`error`/`onclose`；`searchParams()` 仅在同步时写入 `mode=sync`。
- `view.mjs` 新增“实时推送 / 同步”两段式开关与点击绑定、活动态渲染（无 WebSocket 时禁用“实时推送”）；实例化传入 `url => new WebSocket(url)`；实时模式下边到边渲染结果卡片、仅在无任何结果时才显示骨架屏，标题栏显示已收到条数。
- `index.html` 新增 `#mode-toggle` 两段按钮；`style.css` 新增 `.mode-toggle`/`.mode-button` 样式。

测试：

- `frontend/model.test.mjs` 新增 5 项：默认 ws 逐帧累积并在 `done` 定稿、`error`/`all_failed` 报错、开启新搜索关闭旧 socket、`mode=sync` 绕过 socket、无 socket 回退 HTTP；该项集共 19 项。
- Rust 326 项、Node 71 项（`frontend/model.test.mjs` 19 + `src/runtime/core.test.mjs` 52）、`cargo fmt --check`、Clippy（`-D warnings`）通过。未对上游站点发起真实请求。

## 红果分集完整度（官网预览标注）

红果官网的 `_ROUTER_DATA` 只公开部分分集：`seriesDetail.episode_cnt` 为全剧集数，`accessible_episode_cnt` 为官网公开集数，`vid_list` 只含可访问分集。本批参照 jackotom/hongguo-drama 的 `parseEpisodeListHtml` 优化 `scripts/hongguo.js`（1.1.1 → 1.2.0）：

- 详情优先按 `loaderData['player_(series_id)/page']`、`['player_(series_id)/(vid)/page']`、`detail_page` 选当前播放/详情对象，再回退到遍历 `loaderData`，避免误取推荐列表里的 `seriesDetail`。
- 分集 ID 同时接受旧纯数字与官网当前的 `v1_...` 令牌（`^(?:\d{1,30}|v\d+_[A-Za-z0-9_-]{8,128})$`）。
- `number_of_episodes` 取 `episode_cnt`（回退 `series_episode_info.episode_cnt/episode_total_cnt`）表示全剧集数；`vid_list` 长度即为赛季 `episode_count`。
- 当官网公开集数少于全剧集数时，返回可访问分集并追加 `warnings`（“官网仅公开前 N 集（全剧共 M 集），完整分集需在红果短剧 App 查看”），不伪造完整目录；未截断时不产生警告。
- 完整分集路径依赖 jackotom/hongguo-drama 的 OpenHongguo WebAssembly 设备注册与签名 App 接口，需要 `crypto`/WASM 与跨域签名，受控 QuickJS 沙箱无法复刻，故仅做诚实的预览标注（见 THIRD_PARTY_NOTICES.md）。

测试：`src/runner/tests.rs` 新增 2 项（截断时 `number_of_episodes=39`、`seasons[0].episode_count=2`、`warnings` 含 “2 集/39”；未截断时无警告）。真实调用 `/details?source=hongguo&id=7683796062888283160` 返回 `number_of_episodes=39`、官网当前公开 3 集、`warnings` 说明余下分集需在 App 查看。Rust 328 项、Node 71 项、`cargo fmt --check`、Clippy（`-D warnings`）通过。

## 通用 WASM 沙箱（wasmi + WASI preview1）

新增 `src/wasm.rs`，用纯 Rust 的 `wasmi` 解释器执行 WASI preview1 命令模块（`_start`，stdin→stdout），不依赖 wasmtime、Node 或系统动态库：

- 宿主桥接：`src/runner.rs` 在 `__fetch` 旁注册 `__wasm(module, stdin, options)`，与其它桥接同样返回 JSON 信封；每次脚本执行最多 32 次调用。
- 沙箱约束：模块 base64 解码后 ≤4 MiB；不挂载文件系统、不开放网络、无环境继承；线性内存默认 64 MiB、最大 256 MiB（`StoreLimits` + `trap_on_grow_failure`）；燃料预算默认 50,000,000、最大 500,000,000（`Config::consume_fuel` + `Store::set_fuel`）；stdout/stderr 各 ≤4 MiB（`CappedBuffer`），超限报错；执行前后均检查脚本截止时间；非零 `proc_exit` 以 `exit_code` 返回，trap/耗尽燃料报错。
- `options`：`entry`（默认 `_start`）、`args`、`env`、`memory_limit`、`fuel`、`stdin_base64`、`output`（`utf8`/`base64`）。
- `src/runtime/core.js` 新增 `base64_encode`/`base64_decode`（QuickJS 无 `TextEncoder`/`atob`）与 `wasm_run(module, input?, options?)`。

测试：

- `src/wasm.rs` 10 项：base64 往返/拒绝非法输入、stdout 写入、stdin 回显、base64 stdin/stdout、`proc_exit(3)`、低燃料无限循环报错、超大内存被拒、`CappedBuffer` 超限、非法输出编码。
- `src/runner/tests/wasm_bridge.rs` 3 项：经 QuickJS 宿主回显 stdin 为标题、`exit_code` 透传、非法模块 base64 报错。
- `src/runtime/core.test.mjs` 新增 2 项：base64 往返（含 UTF-8）、拒绝非法输入。
- Rust 341 项、Node 73 项、`cargo fmt --check`、Clippy（`-D warnings`）通过。未对上游站点发起真实请求。

## 前端：搜索结果按来源筛选

在结果区新增可交互的来源筛选条（不重新发起搜索）：

- `frontend/model.mjs`：`state.search` 增加 `sourceFilter: []`，在构造函数、`setResource` 与每次 `search()` 重置时清空；新增 `toggleSourceFilter(id)`（切换包含关系并 `emit("search")`）、`clearSourceFilter()`（置空恢复全部）、`filteredResults()`（空筛选返回全部，否则按 `source` 过滤，返回保留完整列表下标的 `{item, index}` 数组）。
- `frontend/index.html`：在 `#source-status` 与 `#results` 之间新增 `#source-filter`（`role="group"`，默认 `hidden`）。
- `frontend/view.mjs`：`bind()` 增加 `#source-filter` 上的 `[data-filter-source]` 点击委托（空值调用 `clearSourceFilter`，否则 `toggleSourceFilter`）；新增 `renderSourceFilter`（按 `search.sources` 顺序再按结果首次出现顺序，渲染“全部 + 各来源”胶囊与结果数，`aria-pressed` 表示选中；无结果或非可搜索资源时隐藏）；`renderSearch` 改用 `filteredResults()` 渲染卡片并沿用完整下标（选择、高亮、关闭定位不受影响），筛选后本页无结果时显示“当前来源筛选下本页没有结果 / 显示全部来源”空态，说明文字追加“已筛选显示 N 项”，翻页仍以完整结果数为准。
- `frontend/style.css`：新增 `.source-filter`/`.source-filter-chip`/`.source-filter-count` 及选中态样式。

测试：

- `frontend/model.test.mjs` 新增 2 项：筛选按来源收窄且保留完整下标（含“全部/多选恢复/清空”），新搜索与资源切换清空筛选；该项集共 21 项。
- Rust 341 项、Node 75 项（`frontend/model.test.mjs` 21 + `src/runtime/core.test.mjs` 54）、`cargo fmt --check`、Clippy（`-D warnings`）通过。未对上游站点发起真实请求。

## 前端：来源菜单搜索框与勾选即刷新结果

- `frontend/model.mjs`：`draft` 新增 `sourceQuery: ""` 与 `setSourceQuery(value)`（仅 UI 过滤，不进入请求或 URL）；`toggleSource(id)` 改为同时把所选来源写回 `state.search.sourceFilter` 并 `emit("form")`+`emit("search")`，从而勾选/取消来源后即时刷新已显示结果而不重新请求；新增 `clearSources()` 统一清空 sources/includeAdult/sourceQuery 并复位筛选；`search()` 起始把 `sourceFilter` 初始化为本次查询的来源快照 `[...query.sources]`，使筛选条与来源菜单选择一致。
- `frontend/index.html`：来源面板新增 `#source-query`（按名称筛选）与 `#source-empty`（无匹配提示）。
- `frontend/view.mjs`：绑定 `#source-query` 输入到 `setSourceQuery`；`renderForm` 同步输入值并按名称/id 过滤 `.source-option`、显示无匹配提示；`clear-sources` 改调 `clearSources()`。
- `frontend/style.css`：新增 `.source-query` 与 `.source-empty` 样式。

测试：

- `frontend/model.test.mjs` 新增 2 项：来源菜单查询词不影响所选来源/请求参数；勾选/取消来源即时刷新 `filteredResults()` 且不触发新的 `search` 请求。
- Rust 341 项、Node 77 项（`frontend/model.test.mjs` 23 + `src/runtime/core.test.mjs` 54）、`cargo fmt --check`、Clippy（`-D warnings`）通过。未对上游站点发起真实请求。

## 浏览器验证：复用 sandbrowser 的 Cloudflare 凭证

被 Cloudflare 拦截的来源（`javlibrary` 等）可通过外部 `sandbrowser` 服务完成挑战，再由本服务复用其 Cookie 与 User-Agent。

- `src/clearance.rs`：新增 `ClearanceStore`（`base`/`token`/`sandbox` + 按主机缓存的 `Credentials`）。`solve(url)` 调用 `POST <base>/sandbox/<sandbox>/browser/solve`（Bearer 可选，120s solve 预算，150s 客户端超时），校验 `code==0`、非空 `user_agent` 与 2xx `status` 后缓存；`headers_for(url)` 仅返回域名/路径匹配且未过期、至少含一项 Cookie 的 `(Cookie 头, User-Agent)`。
- `src/runner.rs`：`fetch` 在发出请求前按 `manifest` 校验 URL 后再用 `headers_for` 补齐 `Cookie`/`User-Agent`（脚本显式设置的同名头优先，大小写不敏感）；`execute`/`run_with_clearance` 透传 `Option<Arc<ClearanceStore>>`，`inspect`/`run` 传 `None`。
- `src/api.rs`：`AppState` 增加可选 `clearance` 与 `with_clearance`；新增管理接口 `POST /admin/clearance`（`Bearer ADMIN_TOKEN`），body `{"source","url"}`，要求 `https` 且主机在该来源 `manifest.domains` 内，返回 `{source,host,user_agent,cookie_count}`；`invoke` 改调 `run_with_clearance`。
- `src/main.rs`：读取 `SANDBROWSER_URL`/`SANDBROWSER_TOKEN`/`SANDBROWSER_SANDBOX`，齐备时构造 `ClearanceStore`。
- `src/runtime/core.js`：`cookie_config_schema` 增加可选 `user_agent`；`http` 在无同名头时注入 `config.user_agent`（手动配置路径）。
- `README.md`、`docs/scripts.md` 记录环境变量、接口用法与“自动重放、仅内存缓存、需定期刷新”的限制。

测试：

- `src/clearance.rs` 3 项：按域/路径/过期筛出 Cookie 并返回 UA；其他主机与全过期条目返回 `None`；拒绝非法 sandbox id 与非 HTTP(S) base。
- `src/runner/tests.rs` 新增 1 项：为 `example.com` 预置凭证后，`run_with_clearance` 发起请求时载荷头包含 `Cookie: cf_clearance=token` 与 `User-Agent: Browser/9.0`。
- Rust 345 项、Node 77 项、`cargo fmt --check`、Clippy（`-D warnings`）通过。未连接真实 `sandbrowser`（本机 8000 端口未运行），solve 路径以接口契约与载荷测试覆盖。

## 浏览器验证：连接真实 sandbrowser（本机端到端）

- 在 `/Users/mayfair/Documents/other/sandbrowser` 用 Go 1.23.0 构建并以 `VERGE_HOST=127.0.0.1`、`VERGE_PORT=8000`、`VERGE_SANDBOX_RUNTIME_IMAGE_XVFB_VNC=sandbrowser-runtime:local` 启动管理 API；`POST /sandbox {"default_url":"about:blank"}` 创建沙箱 `sb_e2a48389b033`（容器运行中）。
- `POST /sandbox/sb_e2a48389b033/browser/solve` 对 `https://www.javlibrary.com/cn/` 返回 status 200、`cf_clearance`/`dm`/`timezone` 三个 Cookie 和浏览器 User-Agent；同一 URL 无 Cookie 时为 403。
- media_profile_api 以 `SANDBROWSER_URL=http://127.0.0.1:8000`、`SANDBROWSER_TOKEN`、`SANDBROWSER_SANDBOX` 重启后，`POST /admin/clearance {"source":"javlibrary","url":...}` 预热成功；随后 `/search?...&sources=javlibrary&include_adult=true` 返回 20 条，`/details?source=javlibrary&id=/cn/javmezzbqu.html` 返回标题、发行日期与封面，均 200，无 403。
- 同期修正 `scripts/javlibrary.js` 的旧选择器：站内媒体链接现为 `/cn/<slug>.html`（旧版为 `?v=`），`id_pattern` 与 `origin` 同步更新；`src/runtime/core.js` 的 `html_source` 新增可选 `link_base`（默认 `origin`）用于相对链接解析，其他脚本行为不变。
- 回归：Rust 345 项、Node 77 项、`cargo fmt --check`、Clippy（`-D warnings`）通过。

## 豆瓣影视 / 音乐 / 图书来源

新增 `douban_movie`、`douban_music`、`douban_book` 三个非成人脚本，均声明 `media:["search","details"]`，分类为 `video`。

- 搜索改用建议 JSON 接口（`www.douban.com/search` 的匿名 HTML 现已 302 到 `sec.douban.com` 反爬页）：影视 `movie.douban.com/j/subject_suggest`（`episode` 非空即电视剧，`sub_title` 作原名）、书籍 `book.douban.com/j/subject_suggest`（`type:"b"`），音乐因 `music.douban.com/j/subject_suggest` 恒返回空数组，改用全站 `www.douban.com/j/search_suggest` 并过滤 `type==="music"`，从 `card_subtitle`（如 `9.5分 / 周杰伦 / 2000`）解析评分与年份。建议接口只返回单屏结果，因此 `page>1` 直接返回空列表而不发请求。
- 详情因桌面条目页对匿名客户端 302 到反爬页，改用移动端 JSON `https://m.douban.com/rexxar/api/v2/{movie|tv|music|book}/<id>`（iPhone UA + `Referer: https://m.douban.com/`）。
- 模型新增 `music` / `book` 两种 `media_type`（复用 movie 的字段形状）；`item()` 允许这两种类型；前端类型名增加“音乐/书籍”。图书把作者放入 `credits.crew`（job=Author），出版社放入 `production_companies`；专辑把演唱者放入 `credits.cast`，发行方放入 `production_companies`。
- 详情 ID 为 `movie:<id>` / `tv:<id>` / `music:<id>` / `book:<id>`，与搜索结果一致。

测试：

- `src/runner/tests/douban.rs` 8 项：影视搜索按 `episode` 区分电影/电视剧（原名、年份、去掉 `?suggest=` 的首页）、分页空页不请求上游、电影详情（演员/导演/时长/发行日期）、电视剧详情（`seasons:[]` 且无 runtime）、非法 ID 与错误载荷、音乐搜索（过滤非 music 卡片、解析评分/年份）与详情、图书搜索与详情（仅年月不产生 release_date）、三个 manifest 声明的搜索/详情域名与分类。
- Rust 353 项、Node 77 项、`cargo fmt --check`、Clippy（`-D warnings`）通过。搜索/详情以真实响应结构构造的离线夹具验证，未对上游发起请求。

## Cookie 文件：按域名注入并暴露给脚本

新增 `COOKIE_FILE` 环境变量，读取浏览器导出的 Cookie JSON（`{url,cookies[],headers}`），让脚本在无 `sandbrowser` 时也能带上域匹配的登录态/`cf_clearance`。

- `src/clearance.rs`：抽出共享的 `cookie_header(cookies,url)`（按主机后缀 + 路径 + `expires` 过滤后拼接），`ClearanceStore::headers_for` 复用它；新增 `CookieJar`（`load`/`parse`/`cookies_for`/`headers_for`），从文件读取 `cookies[]` 与 `headers.User-Agent`（大小写不敏感），丢弃空 name/value，要求至少一条 Cookie。
- `src/runner.rs`：`fetch` 在 `sandbrowser` 凭证之后再用 `CookieJar` 注入 `Cookie`/`User-Agent`（脚本显式同名列优先，大小写不敏感）；新增宿主函数 `__cookies(url)`，经 `checked_url`（HTTPS:443 + `manifest.domains`）校验后返回匹配的 Cookie 字符串或 null，`execute`/`run_with_context` 透传 `Option<Arc<CookieJar>>`。
- `src/runtime/core.js`：新增 `cookies_for(url)`（`unwrap(__cookies(...)) ?? null`）。
- `src/api.rs`：`AppState` 增加可选 `cookies` 与 `with_cookies`，调用脚本时透传。
- `src/main.rs`：读取 `COOKIE_FILE` 并在非空时构造 `CookieJar`。
- `.gitignore` 忽略 `/.local`（Cookie 导出常含敏感值）；`README.md` 记录环境变量、文件格式、注入优先级与 `cookies_for` 的域名限制。

测试：

- `src/clearance.rs` 2 项：域/路径/过期筛选与 `User-Agent` 解析（子域命中、异域返回 `None`）；空/畸形文件被拒绝。
- `src/runner/tests.rs` 新增 1 项：写入临时 Cookie 文件后，`run_with_context` 请求带 `Cookie`/`User-Agent`，且脚本 `cookies_for()` 返回同样字符串。
- Rust 356 项、Node 77 项、`cargo fmt --check`、Clippy（`-D warnings`）通过。

## CDP 浏览器宿主与 17 条 useCDP 规则

新增真实 CDP 浏览器宿主，使需要 JavaScript 渲染或持久会话的来源不再只能以受控 HTTP“冒充”：

- `src/browser.rs`：`BrowserSettings` 支持直连 `CDP_URL`/`CDP_TOKEN`（`ws`/`wss`，优先）与复用 sandbrowser（`POST /sandbox/{id}/cdp/apply` 取一次性票据）；`BrowserState` 每次执行惰性连接并新建独立浏览器上下文（`Target.createBrowserContext`→`createTarget`→`attachToTarget`），结束显式 `closeTarget`+`disposeBrowserContext`。高层操作 `open`/`source`/`eval`/`cookies`/`set_cookies`/`screenshot` 与原始 `raw` 共用调用预算；`Browser.close` 等破坏性方法与 `Page.navigate`/`Target.createTarget` 的未声明主机被拒绝。`info` 与 `restart` 供管理接口调用。
- `src/runner.rs`：invocation 模式注册 `__browser(op,argsJSON)` 与 `__cdp(method,paramsJSON,sessionId)`，先做 URL/方法校验再走测试 mock，最后真实 dispatch；未配置时返回 “browser is not configured”；执行结束调用 `finalize()`。
- `src/runtime/core.js`：新增 `cdp`/`browser_open`/`browser_eval`/`browser_cookies`/`browser_set_cookies`/`browser_screenshot` 与同形的 `browser_http`/`browser_json`；`browser_http` 合并 `ctx.config.cookie`/`user_agent`（脚本显式头优先），不静默回退 `http()`。
- `tools/stash_convert.rb`：识别 `driver.useCDP`，把主 fetch 与 subScraper 改为 `browser_http` 并生成 Cookie/UA/等待常量；重新生成 12 条声明式规则（AussieFelatioQueens、Caribbeancom-JP、DirtyFlix、FrolicMe、HouseOfGord、IrmaosDotados、LordAardvark、Milovana、MyCherryCrush、NVGNetwork、RealityStudio、Strokies）。
- 手写 5 条：`stash_dmm_doujin.js`（图库 URL）、`stash_fakku.js`（图库 URL）、`stash_xslist.js`（演员搜索/URL）、`stash_iwantclips_cdp.js`（`iwc-new-design=on` Cookie，媒体搜索/片段 + 演员搜索，片段以标题搜索取首条并记录语义损失）、`stash_ladyboygold.js`（9 方法，主体走 NATS `tour_api.php/content/*` JSON，`show_video.php`/演员页走浏览器 XPath）。
- `src/main.rs`/`src/api.rs`：读取 `CDP_URL`/`CDP_TOKEN`（复用 `SANDBROWSER_*`）构造 `AppState.browser`；新增 `GET /admin/browser`（+ `/api/v1`，未配置 503）返回 `{backend, version, target_count}`，与 `POST /admin/browser/restart`（+ `/api/v1`，sandbrowser 调 `/sandbox/{id}/browser/restart`，直连 400）。
- `README.md`、`docs/scripts.md`、`docs/stash-community-migration-plan.md`（阶段 4 部分完成、4.39 节）、inventory（5 条 `implementation` 补齐，`ported_rule_files` 605→610、`ported_js_scripts` 603→608）与 `THIRD_PARTY_NOTICES.md` 同步更新。

测试：

- `src/browser.rs` 7 项：settings 优先级与校验、sandbox id、票据 TTL 等。
- `src/runner/tests/browser_cdp.rs` 7 项：域名拒绝（在校验阶段，无需 mock）、`source` 返回与 headers/cookies/wait 透传、页面元数据、调用预算共享、未配置报错、原始 CDP 黑名单与导航校验。
- `src/runner/tests/stash_browser_cdp.rs` 13 项：12 条声明式规则各 1 项 + 外来 URL 拒绝；`stash_dmm_doujin.rs` 2 项、`stash_fakku.rs` 2 项、`stash_xslist.rs` 3 项、`stash_iwantclips_cdp.rs` 3 项、`stash_ladyboygold.rs` 8 项。
- `src/api/tests.rs` 2 项：管理路由需令牌与已配置浏览器（401/503）、restart 拒绝直连（400）并以本地 mock 端点校验 sandbrowser POST 路径与 Bearer。
- Node `src/runtime/core.test.mjs` 覆盖 `browser_http` 头/config 合并与 `cdp` 透传。
- 全量：Rust 403 项、Node 82 项、`cargo fmt --check`、Clippy（`-D warnings`）通过。未在 CI 中运行真实浏览器；本机 sandbrowser 仅作手工冒烟。其余 30 条 `useSurf` 规则仍待阶段 4 后续批次。

## Sandbox OpenAPI 客户端 OuterBrowser（2026-12-05）

- 新增 `src/outer_browser.rs` 与 `@media/core` 的 `OuterBrowser` 类，所有脚本可调用独立的 sandbox HTTP 控制通道。使用 `SANDBROWSER_URL`、可选管理令牌和默认实例 ID，支持健康检查、实例查询、导航、原会话求解、内容、截图、动作、诊断与 CDP 票据。
- 持久会话和调用预算独立于 fetch / CDP。脚本指定的 hostname 需匹配宿主配置；导航检查声明域名，按 OpenAPI 允许 HTTP(S)、自定义端口及普通导航的 `about:blank`。求解为 HTTP 返回预留 15 秒；响应解包检查 HTTP 状态、业务 code 与动作 ok。
- 新增 5 项测试：模拟 HTTP 服务验证方法/路径/请求体/Bearer、失败响应与空列表、配置/导航/预算校验、求解超时与结果，以及 API 调度到脚本（同时配置直连 CDP 时仍走 sandbox HTTP）。模拟服务器未连接任何真实浏览器。
- 全量 Rust 415 项、Node 82 项、`cargo fmt --check`、Clippy（`-D warnings`）、`git diff --check` 通过。Cargo 使用临时 CARGO_HOME 与 sparse registry 配置避开编辑器的共享缓存锁；项目依赖和锁文件未修改。
- 只读取了 sandbox OpenAPI 和 browser-go 的 CDP/求解代码；真实页面导航、挑战求解和交互由用户手动验证。
- 后续将 `OuterBrowser.navigate()` 的默认 `flaresolverr` 改为 `1`，JS 与宿主均应用默认值，显式传 `0` 仍关闭求解。本机 `.env` 将脚本超时配置为 120000 毫秒并重启服务。5 项 OuterBrowser 模拟测试、83 项 Node 测试、构建、格式与 diff 检查通过。

## JAVLibrary 改为 sandbox 原会话取页（2026-12-05）

- `javlibrary` 升级为 1.5.0：搜索和详情通过 `OuterBrowser.navigate()`（默认 `flaresolverr:1`）导航求解，再调用 `content()` 读取页面渲染后的 HTML。browser-go 内容接口优先使用 CDP 的 `DOM.getDocument` / `DOM.getOuterHTML`。移除普通 HTTP 403 后求解 Cookie 并重试 HTTP 的路径，以及已不使用的脚本 Cookie 配置声明。
- 保留列表、精确番号跳转、详情及空搜索解析；增加空 HTML、验证页、错误 tab / 并发导航导致 URL 不匹配的明确错误。
- 5 项来源测试改用本机模拟 sandbox HTTP 服务，验证 navigate → content 顺序、默认求解参数、读取 live DOM 而非求解响应 HTML、搜索跳转和错误分支。普通 fetch 安装拒绝调用的 mock；共享成人来源契约测试同步覆盖浏览器取页。
- 本机只读查询 sandbox 实例列表后，将运行实例接入被 Git 忽略的 `.env` 并重启服务。全量 Rust 415 项、Node 83 项、格式、diff 与 Clippy（`-D warnings`）检查通过；真实搜索和浏览器交互由用户在前端手动验证。

## 媒体服务 OpenAPI 与 Swagger UI（2026-12-06）

- 新增 `/openapi.json`、`/openapi.yaml`、`/docs/`；`/docs` 重定向到带斜线入口。规范与 Swagger UI 5.36.0 静态资源内嵌于 Rust 二进制，资源按白名单提供，保留第三方许可，不依赖 CDN 或运行时 Node。
- OpenAPI 3.0.3 覆盖 41 个业务操作，包含 `/api/v1` 和 `/api/ping` 别名、搜索与 WebSocket 帧、四类资源详情、脚本管理、clearance 与浏览器管理。普通接口声明无需鉴权，管理接口声明 ADMIN_TOKEN Bearer；记录参数别名、框架纯文本错误及搜索全部失败的特殊 502/code=1002 包装。
- `tools/openapi/generate.mjs` 生成 JSON/YAML，标准校验器验证规范及相互一致性，并检查路由/方法覆盖、别名、鉴权及 20 个 Rust 结构体的序列化字段。Node 测试检查 Swagger 配置；Rust 测试检查公开文档、资源类型、重定向与非白名单路径 404。
- Rust 416 项、前端/运行时 Node 83 项、Swagger 配置 1 项、OpenAPI 校验、构建、格式、diff 与 Clippy（`-D warnings`）通过。
- 重启本机服务后，HTTP 检查 JSON、YAML 和 Swagger UI 三个入口均为 200，在线规范与已校验产物一致。未打开或自动化浏览器；界面及 Execute 操作由用户手动验证。

## 搜索与详情的 /api 别名（2026-12-07）

- 新增 `GET /api/search` 与 `GET /api/details`，复用原有搜索、详情处理函数，参数别名、校验和响应保持一致；现有 `/search`、`/details` 及 `/api/v1` 路径继续可用。
- OpenAPI JSON/YAML 与 README 同步更新，规范现覆盖 43 个业务操作；文档校验扩展到所有 `x-alias-of` 声明。
- 新增别名契约测试，使用本地合成脚本核对搜索结果、详情完整响应、`q`/`platform` 参数及空搜索词 400，不调用真实上游或浏览器。该测试、规范校验、构建、格式与 diff 检查通过。

## 定时预热 Cloudflare 挑战（2026-12-08）

- 新增 `CLEARANCE_WARM_FILE` 指向的 JSON 配置（`interval_secs` 默认 1800、范围 1–86400，`targets` 非空），启动后立即预热一轮并按间隔重复。配置读取/解析失败只告警并禁用预热，不阻断服务启动。
- `src/api.rs` 抽出 `solve_clearance_target`（返回 `(StatusCode, String)`），复用 clearance 未配置 503、来源不存在 404、非绝对 HTTPS 400、主机未在 `manifest.domains` 声明 400、求解失败 502 的校验；`refresh_clearance` 改为调用它再组装原响应，状态码与文案不变。
- `src/warm.rs` 后台任务顺序求解每个 target，成功/失败均记录日志，失败跳过；每轮按最新脚本快照重新校验，热更新脚本被尊重。`warm -> api` 为单向依赖，任务随进程退出结束。
- 新增 7 项 `warm` 单元测试（默认/显式间隔、空 targets、间隔越界、非 HTTPS/相对/无主机 URL、空来源、配置文件错误不回显内容）与 2 项 API 测试（拒绝未知来源/http/未声明主机且不联网；`spawn_json_server` 求解成功后轮询 `headers_for` 命中 `cf_clearance=token` 并断言收到 `POST /sandbox/sb_test/browser/solve`）。
- 无新增 HTTP 路由，OpenAPI 不变。全量 Rust 426 项、Node 83 项、`cargo fmt --check`、Clippy（`-D warnings`）、`git diff --check` 通过。

## 豆瓣手机端来源 douban_mobile（2026-12-09）

- 新增 `scripts/douban_mobile.js`（`category:video`、`default_enabled:false`、`domains:["m.douban.com"]`）。搜索走手机端 rexxar `GET /rexxar/api/v2/search/subjects`，`start=(page-1)*20&count=20` 分页，`type=movie` 同时返回电影与电视剧；`subjects.items[].target_type`（`tv`/`movie`）直接区分类型，`target` 提供标题、海报、评分、年份。详情走 `GET /rexxar/api/v2/{tv|movie}/<id>?for_mobile=1`，复用 `movie:<id>`/`tv:<id>` ID 约定，映射简介、评分、季/上映日期、类型、演职员与（电影的）片长。
- 搜索/详情均使用 iPhone UA 与 `m.douban.com` Referer；匿名桌面页会把客户端导向反爬页，故统一走手机端接口。搜索结果摘要附带 `vote_average`/`vote_count`。
- 新增 5 项 `src/runner/tests/douban.rs` 测试（rexxar 搜索映射电影+剧集、`start` 分页、电影详情、剧集详情无片长、非法 ID 与错误响应报错），并把 `douban_scripts_declare_upstream_hosts` 覆盖到新来源。`all_bundled_modules_compile_and_validate` 计数更新为 629。
- 全量 Rust 431 项、Node 83 项、`cargo clippy -D warnings` 通过；本机热更新后 `sources=douban_mobile&keyword=繁花` 返回 20 条，`source=douban_mobile&id=tv:34874646` 与 `id=movie:1292052` 详情解析正确。（注：`javdb` 一项测试因工作区已有的未提交 `scripts/javdb.js`/`src/runner.rs` 改动失败，与本次无关。）

## r18dev 数据库来源与只读 SQL 桥接（2026-12-09）

- 新增通用只读宿主桥接 `__sql`（`src/sql.rs` + `src/runner.rs`）与 `@media/core` 的 `sql_query(sql, params)` 辅助。QuickJS 脚本本身无文件系统/数据库访问，桥接是让脚本查询本地 PostgreSQL 的唯一途径。
- 三层只读防护：`validate_query` 仅接受单条 `SELECT`/`WITH`（去掉单个结尾分号、拒绝内部分号与非读语句）；连接会话执行 `SET default_transaction_read_only = on`；语句经扩展协议单条执行、参数按 `$1..` 绑定（行值经 `SELECT to_jsonb(__r)::text AS __row FROM (<sql>) __r` 类型无关地回传为 JSON）。SQL 调用每次执行上限 64 条，每个脚本调用懒打开一个连接并复用。
- `Cargo.toml` 新增 `postgres = { version = "0.19", default-features = false }`（同步客户端、`NoTls`，仅支持本地/docker PG；需要 TLS 的服务器不支持）。`Cargo.lock` 已更新（postgres 0.19.15 / tokio-postgres 0.7.19）。
- 新增 `scripts/r18dev.js`（`category:adult`、`default_enabled:false`、`domains:["r18.dev"]`，从不真正抓取），声明 `media: search/details/url/fragment`。搜索按 `title_ja/title_en ILIKE` 与 `UPPER(dvd_id)` 命中 `derived_video`，按 `content_id` 去重、以 `LIMIT page*20`（上限 300）后切片 20 条；详情经 `resolve_content_id`（r18 `id=`/dmm `cid=` URL、content_id、或 JAV 番号查 `dvd_id`）落到 `scene_by_content_id`，联表 `machine_translation` 做标题/简介英文回退，聚合演员/导演/分类/片商/发行方与 DMM 封面；`url`/`fragment` 复用番号解析。时长取 dump 的 `runtime_mins`（分钟）换算成秒（详见 2026-12-09 修正小节）。
- 配置：`src/main.rs` 读取 `SQL_DATABASE_URL`（非空才启用），经 `AppState::with_sql` 注入 `RunServices`；`.env.example` 增加注释示例。未配置时来源报“SQL bridge is not configured; set SQL_DATABASE_URL”。
- 导入 dump（用户周期性手动执行，数据为 CC0）：

  ```bash
  # 下载 r18.dev 每周 dump（latest），导入本地 PostgreSQL
  createdb r18
  curl -L -o r18.sql.gz https://r18.dev/dumps/latest
  zcat r18.sql.gz | psql r18
  # 启动服务前设置：
  #   SQL_DATABASE_URL=postgres://postgres:postgres@localhost:5432/r18
  ```

- 新增测试：`src/sql.rs` 2 项 `validate_query` 单元测试（接受 select/with、剥离结尾分号；拒绝写语句/空/多语句）；`src/runner/tests.rs` 新增 `mock_sql`/`fixture_sql_run`（分支于 SQL 子串并断言参数）；`src/runner/tests/r18dev.rs` 6 项（搜索去重与摘要映射、按 content_id 详情+翻译回退+演职员/分类/双片商、r18 path URL 详情、按番号解析 url、片段按 `catalog_number`、缺记录报错）。`all_bundled_modules_compile_and_validate` 计数更新为 630（成人 619）。`src/runtime/core.test.mjs` 新增 2 项 `sql_query` 测试（编码参数并解包信封、传播宿主错误）。
- 全量 Rust 439 项（438 通过，1 项 `javdb` 因工作区已有的未提交 `scripts/javdb.js` 改动失败，与本次无关）、Node 85 项、`cargo fmt --check`、Clippy（`-D warnings`）通过。本环境未导入真实 dump，端到端查询（`GET /search?sources=r18dev&keyword=...`、`/details`、`/details/url`、`/fragment`）需在有本地库的环境手动验证。

## r18dev 封面主机与时长修正（2026-12-09）

- **封面主机**：`scripts/r18dev.js` 的 `jacket()` 原先对 `digital`/`mono` 用 `awsimgsrc.dmm.com/dig/`，但该主机对 `mono` 标题 404（如 1gar016），只镜像部分 `digital`。现统一改用 `https://pics.dmm.co.jp/<raw path>.jpg`（digital/mono/rental 均可访问；ebook 路径两主机都 302 到 `now_printing`，不可用）。`jacket()` 去掉 `service_code` 参数与 `^adult/` 剥离分支（dump 中真实路径不以 `adult/` 开头）。
- **封面/海报只有一张**：dump 中每个作品只有一个 `jacket_full_url`（`pl` 大图）加 `jacket_thumb_url`（`ps` 缩略），没有独立的“竖版封面 + 横版前后展开”两套高质量图。`pl` 的方向随作品而定：mono 多为横版 800×537（前后展开），digital 单体多为竖版 548×800，digital 合集可能为横版。因此无法拆成两张高清图，`poster_path` 保留这张大图（后来 `backdrop_path` 也复用同一张 `pl` 大图，见下节“详情展开图与演职员”）。
- **前端显示正封面**：`pl` 前后展开是“左=封底、右=封面”（居中为书脊），三例实测一致（ipx00359、1gar016、rki00178）。故 `frontend/style.css` 改为 `.poster-image[data-n$="-poster-image"] { object-fit: cover; object-position: right center; }`：右锚点裁切只显示右半=正封面（裁切后约 360×538，比例 0.669≈2:3，几乎无变形），全分辨率展示且不会出现整张前后展开；普通竖版海报只裁掉约 2–3% 的左边，演员头像/剧照不受影响（选择器用 `data-n`，因 `node()` 设的是 `dataset.n`）。
- **时长**：`derived_video` 实际含 `runtime_mins INTEGER` 列（此前“dump 无时长字段”的判断有误）。`scene_by_content_id` 主查询新增 `v.runtime_mins`，输出 `runtime: runtime_mins ? runtime_mins * 60 : null`；`src/runner/tests/r18dev.rs` 的 `scene_video` 增第 5 参并断言 `runtime == 7380`（123 分钟）。实测：100tv00031=13min→780s、rki00178=958min→57480s、1gar016=120min→7200s。
- 6 项 `r18dev` 测试、`cargo fmt --check`、Node 85 项通过；本机热更新（`.js` 改后重启进程即可，无需重编译）后对真实 dump 验证封面 200 与 runtime 秒值正确。

## r18dev 详情展开图与演职员（2026-12-09）

- `scripts/r18dev.js` 的 `scene_by_content_id` 现同时输出 `backdrop_path`，与 `poster_path` 同一张 `pl` 大图（`item()` 内置 `absolute()` 解析，正好可复用）。语义：`poster_path` 在前端按右半裁切显示正封面，`backdrop_path` 用于详情页展示完整前后展开。
- `frontend/view.mjs` 的 `renderDetail`：当 `item.backdrop_path` 存在时，把详情海报设为可点击（`role=button`、`tabindex=0`、`title/aria-expanded`、Enter/Space 键支持），并在 `detail-links` 增加「查看前后展开大图」按钮；点击切换下方全宽 `<figure class="detail-backdrop">`（`<img>` 按自身宽高比自然展示，不裁切）。切换同步按钮文案（查看/收起）与海报 `aria-expanded`。
- `frontend/style.css` 新增 `.detail-poster-zoomable`（zoom-in/out 光标、hover 阴影、focus-visible 描边）、`.detail-backdrop`/`[hidden]`、`.detail-backdrop-image`（`width:100%;height:auto`，不套用 `object-fit`）。
- 演职员：详情弹窗本已渲染 `credits.cast` 横向条（头像或首字占位 + 姓名 + 角色，无图的 r18dev 演员显示首字），本次无需改动；`ipx00359` 实测 cast 为 `Nanami Misaki`，`backdrop_path` 已填充。
- `src/runner/tests/r18dev.rs` 详情测试新增 `backdrop_path == https://pics.dmm.co.jp/sample/abp00123.jpg` 断言。6 项 r18dev 测试、`cargo fmt --check`、Node 85 项通过；重建（前端为 `include_str!` 嵌入）并重启后，`/details?source=r18dev&id=ipx00359` 返回 `backdrop_path` 非空、CSS 与 view.mjs 已更新。

## r18dev 演员搜索与作品列表（2026-12-09）

- **新能力**：`scripts/r18dev.js` 声明 `capabilities: { media: [...], performer: ["search", "works"] }`。
  - `performer_search(ctx)`：按关键词 ILIKE 匹配 `derived_actress` 的 `name_kanji`/`name_romaji`/`name_kana`，每页 20，返回 `PerformerSummary`（`id` = `derived_actress.id`；`name` = 罗马字优先；`aliases` = 其余非重复姓名；`urls` = `https://r18.dev/videos/vod/movies/list/?id=<id>&type=actress`；`image` = `https://awsimgsrc.dmm.com/dig/mono/actjpgs/<image_url>`，实测该主机 HEAD 返回 405 但 GET 正常）。
  - `performer_works(ctx)`：`JOIN derived_video_actress va` + `derived_video v`，`ORDER BY COALESCE(va.release_date, v.release_date) DESC NULLS LAST`，`LIMIT 20 OFFSET (page-1)*20`，输出 `MediaSummary`。`ctx.id` 为纯数字时直接当 `derived_actress.id`，否则按姓名回退查 id。
- **契约层**：`src/registry.rs` 的 `allowed_operations` 为 `performer` 增加 `works`；`src/models.rs` 的 `normalize_resource` 新增 `"performer" if operation == "works"` 分支，复用 `normalize(..., "search", ...)` 校验为 `MediaSummary[]`；`src/api.rs` 新增 `GET /performer/works`（及 `/api/v1` 别名），参数 `source`（别名 `platform`/`sources`）、`id`、`page`（1..=50），返回 `{page, returned_results, results, total_results:null, total_pages:null, source, source_version, elapsed_ms}`。
- **SQL 桥类型坑**：`__sql` 将 JSON 数字绑定为 `i64`，而 `derived_video_actress.actress_id` 是 `int4`，直接 `actress_id = $1` 会报 `cannot convert between the Rust type i64 and the Postgres type int4`。改为 `va.actress_id::bigint = $1`（列侧向上转型，`$1` 仍按 `int8` 推断）后正常。
- **测试**：`src/runner/tests/r18dev.rs` 新增 4 项（演员搜索结果映射、按演员 ID 分页 works、按姓名解析后 works、未知姓名返回空），共 10 项 r18dev。全量 `cargo test --locked`：442 通过、1 项 `javdb` 失败（工作区已有的未提交 `scripts/javdb.js` 改动所致，与本次无关）；`cargo fmt --check`、Clippy（`-D warnings`）通过；Node 85 项通过。
- **真机验证**（本机 `pg_a9c874e54eb1`，重启重建后的服务）：`GET /performer/search?sources=r18dev&keyword=岬` 返回演员（含头像/别名/站内 URL，`source=r18dev`、`adult=true`）；`GET /performer/works?source=r18dev&id=1041833&page=1|2` 各 20 条、按发行日期倒序且两页不重复；传姓名 `id=Nanami Misaki` 自动解析为同一演员。测得的 `image_url` 无扩展名（如 `akiyama_misaki`）时主机 302 到 `now_printing` 占位图，属 dump 数据本身，按原值保留。

## 详情图片本地缓存（2026-12-09）

- **新模块**：`src/images.rs` 的 `ImageCache`。详情类接口把响应里的图片字段下载到本地目录并以同源路径 `/images/{file}` 返回，由 `GET /images/{file}` 提供访问。覆盖字段：`poster_path`、`backdrop_path`、`credits.cast/crew[].profile_path`、`production_companies[].logo_path`、`seasons[].poster_path`、`seasons[].episodes[].still_path`、演员/图库/图片的 `image`（`homepage` 是页面链接，不改写）。
- **开关**：`main.rs` 读取 `IMAGE_CACHE_DIR`；非空时创建 `ImageCache`（下载超时 15s）并经 `AppState::with_images` 注入。`.env.example` 增加注释示例，本机 `.env` 设为 `.local/images`（`.gitignore` 已忽略 `/.local`）。
- **接入点**：`src/api.rs` 的 `details_for`、`details_url_for`、`fragment_for`（即媒体/演员/图库/图片的 details、details/url、fragment）在返回前调用 `images.localize(&mut data)`。
- **命名与去重**：文件名 = 源 URL 的 128 位 FNV-1a（32 位小写十六进制，无需新增依赖）。同一 URL 只下载一次，命中缓存跳过；写文件先写临时文件再 `rename`（原子），读侧不会读到半截文件。
- **尽力而为**：下载失败保留原远程 URL 且不影响详情响应；单张上限 20 MiB，每响应最多缓存 24 张、并发 6。`/images/{file}` 仅接受 `^[0-9a-f]{32}$`，防目录穿越；按文件头嗅探 `image/jpeg|png|gif|webp|avif`，兜底 `application/octet-stream`，`Cache-Control: public, max-age=86400`。
- **前端**：`frontend/view.mjs` 的 `safeURL` 改为 `new URL(value, location.origin)`，使相对路径 `/images/...` 能基于同源解析渲染（绝对 URL 不变）。
- **测试**：`src/images.rs` 新增 7 项（key 确定性与区分、仅收集图片字段、文件名校验、格式嗅探、缓存命中不改远程且无网络、无图片时无操作、未知文件名读取为 None）。全量 `cargo test --locked`：449 通过、1 项 `javdb` 失败（工作区既有未提交改动，与本次无关）；`cargo fmt --check`、Clippy（`-D warnings`）通过；Node 85 项通过。
- **范围**：仅在详情类接口触发；搜索与 `performer.works` 返回的海报仍是远程 URL，避免一次搜索触发大量下载。

## r18db 数据库容器与 dump 同步（2026-12-11）

- 参考 [javstash/R18dev_SQL](https://github.com/javstash/R18dev_SQL) 的 docker 方案，把 r18.dev 的 PostgreSQL 与 dump 同步做成镜像：新增 `docker/r18db/Dockerfile`（官方 `postgres:17.2-bookworm` 加 wget/ca-certificates/gzip，构建为 `r18db:local`）与 `docker/r18db/setup_db.sh`。
- `setup_db.sh` 先用 `pg_isready` 等待数据库，再 `wget -N https://r18.dev/dumps/latest` 到持久卷 `/dump/latest`；若 dump 未变化且 `r18` 库已存在则跳过；否则终止该库现有连接、`DROP`/`CREATE DATABASE r18`，以 `zcat | psql -v ON_ERROR_STOP=1` 导入。可在数据库容器内执行 `docker exec -it r18db /setup_db.sh`，或以一次性服务 `docker compose run --rm r18db-sync` 刷新。
- `docker-compose.yml` 新增 `r18db`（命名卷 `r18db-data`、`r18db-dump`；宿主端口 `127.0.0.1:5433`，可用 `R18DB_PORT` 覆盖；`pg_isready` 健康检查）与一次性 `r18db-sync`（`depends_on: r18db condition: service_healthy`，`restart: "no"`，同镜像覆盖 entrypoint）。`media` 服务增加对 `r18db` 的 `service_started` 依赖。
- `config.example.json` 的 `sql_database_url` 改为 Compose 内置地址 `postgres://postgres:postgres@r18db:5432/r18?sslmode=disable`；宿主机直接运行 API 时用 `127.0.0.1:5433`（与 `r18db` 暴露端口一致）。README 的 Compose 说明与配置表同步更新。
- 验证：`docker compose config -q` 通过；本机 Docker daemon 未运行（OrbStack 未启动），镜像构建与真实 dump 导入/查询未在本环境实测。

## r18dev 搜索合并日英行与 language 参数（2026-12-11）

- **问题**：dump 中同一作品常同时存在 `digital`（含英文名）与 `mono`/`rental`（仅日文名）两行，`dvd_id` 相同但 `content_id` 不同；此前按 `content_id` 去重，导致 `IPX-359` 返回英文、日文两条结果。
- **合并键**：`scripts/r18dev.js` 新增 `work_key` = 归一化 `dvd_id` + `title_ja`（两者缺一时回退 `content_id`）。仅按 `dvd_id` 不够：dump 中同一 `dvd_id` 可被多个不同作品复用（如 `SS-012` 有 7 行、5 个不同标题），必须叠加 `title_ja` 才可安全合并；实测按 `(dvd_id,title_ja)` 分组时组最大仅 4 行（1139245 个单行、193397 个双行）。
- **输出**：每条结果只返回一次，`title` 按请求参数 `language`（别名 `lang`，默认 `en-US`）选择英文或日文名（`ja*` 选日文），`original_title` 始终为真正的日文原名；代表行优先 `digital`（竖版正封面/稳定 id）。为补偿一对变体占两行，SQL 取数上限改为 `min(page*40, 600)`。
- **契约层**：`src/api.rs` 的 `SearchQuery` 新增可选 `language`（默认 `en-US`，校验 1..32 字符无控制符），经 `SearchPlan` 传入 `media.search` 的 ctx（同步 `/search` 与 `/ws/search` 均生效）。OpenAPI 生成器新增 `Language` 查询参数并重新生成 `docs/openapi.*`；README 搜索/WebSocket/r18dev 段落同步说明。
- **测试**：`src/runner/tests/r18dev.rs` 的搜索测试改为断言合并、同 `dvd_id` 不同标题不合并、`language=ja-JP` 取日文名，r18dev 共 12 项；`src/api/tests.rs` 新增 `search_forwards_language_with_en_us_default`。全量 `cargo test --locked`：454 通过、1 项既有 `javdb` 失败（与本次无关）；`cargo fmt --check`、Clippy（`-D warnings`）、Node 85 项通过。
- **真机验证**（重建 `media` 镜像并热更新脚本后）：`/api/search?sources=r18dev&keyword=IPX-359` → 1 条（英文 title + 日文 original_title，`sources[0].version=1.1.0`）；`language=ja-JP`/`lang=ja` → 日文 title；`keyword=SS-012` → 5 条不同作品，未被错误合并。

## r18dev 演员详情与内联作品列表（2026-12-18）

- **能力**：`scripts/r18dev.js`（v1.2.0）声明 `performer: ["search", "details", "url", "works"]`；抽出 `actress_summary` 与 `works_page`，新增 `performer_details`（按数字 ID 或姓名解析演员，返回演员摘要 + `works` 第一页最新 20 条 + `warnings: []`）与 `performer_url`（解析 r18.dev 演员列表链接 `?id=<数字>`）。`performer.search` 与 `performer.works` 行为不变。
- **契约层**：`src/models.rs` 的 `PerformerDetails` 新增 `works: Vec<MediaSummary>`（默认空，校验每条作品摘要，上限 500 条）；OpenAPI 生成器补充 `PerformerDetails.works`、`PerformerWorksData`/`PerformerWorksResponse`、`/performer/works` 路由、能力枚举中的 `performer.works`，并同步补上缺失的 `GET /images/{file}` 路由文档后重新生成 `docs/openapi.*`（46 个操作与 axum 一致、20 个模型 schema 与 Rust 一致）。
- **前端**：`frontend/view.mjs` 在演员详情中渲染 `works` 为“关联作品”卡片网格（点击以 media 资源打开作品详情，`model.openDetails(item, "media")` 新增可选资源覆盖参数）；`frontend/style.css` 新增 `.works-grid`。
- **测试**：`src/runner/tests/r18dev.rs` 新增 4 项（按数字 ID 详情 + 内联 works 映射、按姓名详情、未知演员报错、performer.url 解析）；`src/models/tests.rs` 增加 `works` 默认空、合法作品注入 `source` 与非法作品拒绝断言。`cargo test --locked r18dev` 16 项通过；Node 85 项通过（含 `frontend/model.test.mjs` 与 `src/runtime/core.test.mjs`）。
