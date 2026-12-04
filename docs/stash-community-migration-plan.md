# Stash 社区刮削器全量 JS 迁移计划

将 Stash CommunityScrapers 的全部规则逐项迁移为当前项目可执行、可更新的 JavaScript 来源，并保留各来源真实支持的搜索、URL 详情和片段匹配能力。

**本文是实施计划，不代表已完成全量迁移。** 当前只有 JavDB 完成了社区规则适配。本文按“全部类型均纳入、影视优先实施”安排工作；演员、图库、图片和公共规则也在最终验收范围内。

## 1. 基线与覆盖口径

清点日期：2026-12-02。上游仓库为 [stashapp/CommunityScrapers](https://github.com/stashapp/CommunityScrapers)，固定提交为 `1564334cf827c97e9d5c0a247823b6eedac444ca`。逐项清单、能力与内容哈希见 [stash-community-inventory.json](stash-community-inventory.json)。

| 项目 | 数量 | 含义 |
| --- | ---: | --- |
| YAML 规则文件 | 703 | 本次迁移与追踪的完整基线 |
| 声明入口的规则文件 | 702 | 有搜索、URL 或片段匹配等入口 |
| 公共规则文件 | 1 | `scrapers/Boorus/gelbooru-json.yml`，作为依赖迁移，不生成空壳来源 |
| 涉及影视的规则文件 | 657 | 声明 scene/group 相关入口，优先实施 |
| 其余规则文件 | 46 | 包含非影视入口及上述公共规则，不从全量目标中删除 |
| 不含外部 script 动作的规则 | 542 | 以声明式转换为主，仍需检查选择器、后处理与驱动依赖 |
| 包含外部 script 动作的规则 | 161 | 需要分析并重写对应命令与共享库 |
| Python 文件 | 164 | 包含入口及辅助模块，不等于 164 个独立来源 |
| 声明影视关键词搜索的规则 | 190 | `sceneByName`，不能据此假设其他规则也能搜索 |
| 声明影视 URL 详情的规则 | 637 | `sceneByURL` |
| 声明 group URL 详情的规则 | 101 | `groupByURL` |
| 启用 CDP 的规则 | 17 | 需要浏览器能力评估 |
| 启用 Surf 的规则 | 30 | 需要评估其 HTTP 客户端行为，不能直接视为普通 GET |
| 已适配的规则文件 | 2 | JavDB 中英文规则合并为一个 JS 来源 |
| 已适配的社区 JS 来源 | 1 | [scripts/javdb.js](../scripts/javdb.js) |

以上分类存在交集：同一规则可同时支持影视、演员、图库，也可同时使用声明式解析、外部脚本和浏览器。影视规则中，508 份不含外部 script 动作，149 份包含该动作；具体操作是否依赖外部脚本，需要逐入口审计。

统计必须分别报告“覆盖规则数”“JS 模块数”“实现操作数”和“线上验证操作数”。语言变体或共用站点可以合并到一个模块，但每份上游规则都必须能追溯到实现、测试或明确的阻塞原因。

## 2. 当前依据与实现缺口

| 现有依据 | 发现 | 后续工作 |
| --- | --- | --- |
| [脚本契约](scripts.md)、[注册表](../src/registry.rs) | 当前脚本必须同时导出 search/details，分类仅有 video/adult/short-drama | 增加资源类型与能力声明，兼容仅支持 URL 或片段的来源 |
| [统一模型](schema.md)、[模型实现](../src/models.rs) | 当前只有 movie/tv/video；未知字段会被移除 | 为演员、图库、图片设计独立模型与校验 |
| [运行器](../src/runner.rs)、[核心工具](../src/runtime/core.js) | 已有受控 HTTP、CSS、JSON 和受控 XPath 1.0 子集（[xpath.rs](../src/xpath.rs)）；没有 Python、PowerShell、CDP 或 Surf 执行能力 | 继续补齐命令式与特殊驱动宿主能力，外部脚本逻辑重写为 JS |
| 上游 `pkg/scraper/json.go` | JSON 选择语法使用 GJSON | 按实际 GJSON 特性转换，不能直接按 JSONPath 替换 |
| 上游 `pkg/scraper/definition.go` | 搜索、URL、片段和查询片段是不同入口 | 按入口记录与验收能力，不能只生成两个函数占位 |
| [JavDB 适配](../scripts/javdb.js)、[验证记录](validation.md) | 中英文详情已通过夹具测试；本机线上探针遇到非公网 DNS 解析 | 保留错误状态；补充真实网络与有效配置下的验证 |
| [并发接口](../src/api.rs) | 当前会按来源集合创建任务，并共享并发槽位 | 批量安装前增加启用范围、请求预算和大量来源场景验证 |

当前项目有 18 个内置来源，这不等于完成了 18 个 Stash 社区来源的迁移。现有 56 项 Rust 测试、10 项前端测试是迁移前的回归基线，详细范围见验证记录。

## 3. 执行路线与交付形式

### 3.1 原生 JS 来源

推荐路线保持原生 JS：在开发阶段读取上游规则，将可转换的部分生成或改写为 ES 模块；运行阶段由 Rust/QuickJS 执行，不依赖 Stash 服务、Python 或 PowerShell。不能等价转换的规则进入人工改写队列，不用返回空数组或固定异常的包装脚本代替实现。

生产脚本继续放在 `scripts/` 顶层，以兼容当前目录扫描。新增社区来源采用稳定的 `stash_` 前缀 ID，并建立上游路径到来源 ID 的映射；已有 `javdb` 和其他来源 ID 保持兼容。不同语言规则可以合并，前提是合并后的全部能力都有测试。

仅添加确实需要复用的选择器、请求或后处理工具。共享工具更新要有运行时版本约定，避免升级一个来源后破坏其他已安装脚本。来源规则仍可单独添加、移除和升级。

Stash 服务桥接可作为另行选择的兼容方案，但不作为本计划的默认运行依赖，也不计入“原生 JS 迁移完成”。

### 3.2 能力与数据契约

以下是待实现的设计，不是当前已有的 manifest 字段或 API 行为：

| 能力 | 计划行为 |
| --- | --- |
| 资源类型 | 声明 media、performer、gallery、image，与成人分类分开表达 |
| 操作能力 | 分别声明关键词搜索、URL 详情、片段匹配及支持的资源类型 |
| 不支持的操作 | 在执行前返回明确的 unsupported operation 错误，不返回假空结果 |
| URL-only 来源 | 支持从合法来源 URL 获取详情，并在前端提供链接入口；不伪造关键词搜索 |
| 片段匹配 | 增加结构化输入入口，承载标题、编号、文件名或调用方提供的指纹；不依靠服务端读取调用方文件 |
| 配置与依赖 | Cookie、API Key、语言和必要参数由 config_schema 声明；缺配置与上游失败分别记录 |
| 运行时兼容 | 声明需要的宿主能力及版本，缺少能力时明确报告依赖状态 |

现有 `/search`、`/details` 默认继续表示影视，保留响应包装、来源 ID 和现有调用方式。阶段 1 需确定多资源查询参数或独立路由，以及片段匹配入口，再更新运行器、前端与文档；未实现的入口不能出现在可调用示例中。

影视输出继续使用 TMDB 风格结构。Scene 与 Group 要按真实含义映射，不能把普通合集补造成电视剧季/集。编号使用 catalog_number，人物使用 credits，片商使用 production_companies；分类没有 TMDB 编号时保持未知。演员、图库和图片使用各自模型，不能塞进 movie/video 来绕过校验。

## 4. 实施阶段

| 阶段 | 工作与产物 | 验收条件 | 当前状态 |
| --- | --- | --- | --- |
| 0. 全量审计 | 在现有清单上补充逐操作依赖、共享模块、配置需求和测试记录 | 703 份规则均有归属；别名、合并规则和公共依赖可追溯 | 静态清点已完成，逐操作审计待完成 |
| 1. 契约与调度 | 增加能力声明、资源类型、URL/片段入口、来源启用范围和请求预算 | 旧来源与客户端通过回归；不支持的操作、缺配置和队列超时可区分 | 基础契约已完成：manifest 能力声明、默认启用范围、`/details/url`、`/fragment`、聚合来源预算；演员/图库/图片的执行模型待阶段 5 |
| 2. 声明式规则 | 实现转换工具和必要解析能力，批量迁移 XPath/JSON 规则 | 每项操作通过正向、空结果、结构变化及身份校验测试 | 转换工具已实现 `scrapeJson` 子集（GJSON 多路/数组、replace、parseDate、concat、split、fixed）；首批 10Musume、1Pondo 的 url/fragment 规则已生成并通过测试；受控 XPath 宿主能力已实现（`__xpath` / `xpath` / `xpath_text`）；转换器已支持 `scrapeXPath` 的 `sceneByURL` 与 `sceneByFragment`（`common` 变量文本替换、`queryURL` 模板与 `queryURLReplace`）并批量生成 493 个规则（`scrapeXPath` 444 份含 65 份多 scraper 分派、23 份 `subScraper`、67 份 `javascript`、6 份混合 `scrapeXPath+scrapeJson`；纯 `scrapeJson` 49 份），覆盖 `Title`/`Details`/`Date`/`ProductionDate`/`Image`/`Performers`/`Tags`/`Studio`/`Director`/`Code`/`URL`/`URLs` 与 `replace`/`parseDate`/`map`/`subtractDays`/`javascript`/`subScraper`；多 scraper/多条目按 URL 片段分派（`SCENES`/`OPERATIONS`），支持混合 `scrapeXPath`/`scrapeJson` 场景；首批 6 个有逐站合成夹具，`FrankfurtSexStories` 覆盖 map/Director，`DLsite` 覆盖片段查询与 `2006年1月2日` 日期布局，`NebulaCMS` 覆盖两个 URL 分派到不同 scraper，`FirstAnalQuest` 覆盖 `subScraper` 二次请求搜索页补全日期、`Sheer` 覆盖内联 `javascript` 归一日期，其余由通用测试校验选择器求值（含 `post[].subScraper` 递归）、外来 URL/片段与空文档；GJSON 子集已扩展至 `#(...)`/`#.`/`@flatten`/`@reverse`/`@tostr`/`@values`、对象构造与过滤器管道，依赖这些语义的 26 份 JSON 规则已一并转换；单位换算与演员/图库/图片资源待后续批次（场景 `Groups` 字段生成时直接丢弃，不再阻断场景转换） |
| 3. 命令式规则 | 按共享 API/工具库归并，重写 Python、PowerShell 及辅助模块 | 运行阶段不依赖原解释器；结果与固定输入下的上游行为一致 | 依赖审计已完成：[stash-script-audit.md](stash-script-audit.md) 将 158 份 script 规则归并为 AyloAPI 35、Altwolia 34、独立/小簇 73、特殊驱动 16 批，并标注 token/graphql/algolia/session/browser 等宿主能力；`@media/core` 已补充 `dig`/`replace_all`/`replace_at`/`slugify` 等 py_common 兼容助手（含单元测试）；**AyloAPI 35 规则已完成**：`@media/core` 共享 `aylo` 客户端负责示例令牌发现（set-cookie 或页面 `jwt`）、`site-api.project1service.com` 场景/演员查询、搜索相似度匹配及媒体/演员/图库模型映射，35 个 `stash_*.js` 由 `tools/stash_aylo.mjs` 生成，Babes/Brazzers/Mofos 夹具验证令牌、URL、片段与后处理；groupByURL 因本项目无 group 资源搁置，基于 HEAD 的旧链接重定向与 Aylo 媒体详情（无按 ID 查询）不迁移并记录为限制；**Altwolia 34 规则已完成**：`@media/core` 共享 `altwolia`/`vrp` 客户端 + `tools/stash_altwolia.mjs` 为 34 个站点生成脚本，AdultTime（成员链接改写）、BSkow/Wicked（场景号与伙伴片商）、OpenLife（retired 站点）、PlayboyTV、VirtualRealPorn 夹具通过；**FAKNetwork 5 规则已完成（阶段 3-C 首支）**：`@media/core` 共享 `faknetworks` 客户端 + `tools/stash_faknetworks.mjs` 为 FaKings/MadLifes/Nigged/PepePorn/PornerMates 生成脚本，FaKings URL/搜索、PepePorn 片段夹具通过；**FetishKitsch、Williamhiggins 2 规则已完成（阶段 3-C 第二支）**：手写 REST/JSON 独立脚本并经夹具验证；**Redgifs 1 规则已完成（阶段 3-C 第三支）**：匿名令牌 JSON API，覆盖媒体搜索/链接/片段与图片链接/片段，片段 ID 提取适配本服务的输入字段，经夹具验证；**MilitaryClassified、VNAGirls 2 规则已完成（阶段 3-C 第四支）**：手写 HTML 场景解析脚本，覆盖 slug 标题搜索补全、多演员、嵌套标题清理与 Trailer 封面回退，经夹具验证；**SARJ-LLC 2 规则文件已完成（阶段 3-C 第五支）**：手写 MetArt Network JSON API 脚本，覆盖场景/图库/演员三类资源的搜索与 URL 读取，同时接管声明式 `SARJ-LLC-JSON.yml` 的图库/演员入口，经夹具验证；**ModelCentroAPI 1 规则已完成（阶段 3-C 第六支）**：手写 99 站点 `/sapi/` JSON 客户端，覆盖场景与商店产品两类 URL、页面密钥提取、演员/标签/片商映射，经夹具验证；**Fundorado 1 规则已完成（阶段 3-C 第七支）**：手写 JSON 云 API 客户端，覆盖 49 站点 `/video/<id>` 场景 URL，按 label/OWN_SITES 映射片商与规范站点、阿姆斯特丹 +2 小时日期换算、封面 CDN 回退，经夹具验证；**AMAMultimedia 1 规则已完成（阶段 3-C 第八支）**：手写 40 站点 release JSON API 客户端，覆盖站点/网络片商层级、跨站规范 URL、封面候选选择与日期映射，经夹具验证；**AuntJudys 1 规则已完成（阶段 3-C 第九支）**：手写 HTML 场景解析脚本，覆盖 2 站点标题/日期/简介/演员/标签，模型画廊 `data-setid` 编号与 `src0_4x`→`-full` 封面（分页至多 50 跳，失败时吞掉并保留场景元数据），经夹具验证；**AVMoo 1 规则已完成（阶段 3-C 第十支）**：手写 3 站点 JSON API 客户端，覆盖场景 URL（标题/番号/日期/片商/导演/标签/时长/演员海报）与演员 URL（别名/生日/身高/三围/头像），多语言键回退与图片 CDN 改写，经夹具验证；**Got2Pee 1 规则已完成（阶段 3-C 第十一支）**：手写 HTML 场景解析脚本，覆盖标题/简介/时长/标签/片商，日期取自“相关视频”相对列表的绝对 XPath 遍历（至多 10 跳，失败即省略日期而不丢其它元数据），经夹具验证；**RealJamVR 1 规则已完成（阶段 3-C 第十二支）**：手写脚本合并 Python `sceneByName` 搜索（表单 POST 取 `scenes[]`）与声明式场景/图库/演员 XPath 解析（ld+json 日期与演员、地址对规范 URL、标签时间标记改写、演员档案），覆盖媒体搜索/URL、图库 URL、演员 URL，经夹具验证；**PetersKingdom 1 规则已完成（阶段 3-C 第十三支）**：手写 WordPress REST 场景脚本，覆盖 8 个站点，从页面提取 `wp-json` 接口地址后带 `_embed=1` 取影片与站点名，映射标题/日期/简介/封面/分类标签/Elementor-Bricks 演员，经夹具验证；**NoodleDude 1 规则已完成（阶段 3-C 第十四支）**：手写 Astro island props 解析脚本，递归解码 `[type,value]` 序列，覆盖场景 URL（标题/日期/时长/简介+曲目/封面/标签/演员）与演员 URL（别名/生日/链接/简介/头像），经夹具验证；**MilkyCat 1 规则已完成（阶段 3-C 第十五支）**：手写商店页脚本，`product_2` 双列表格按 `title No`/`update`/`total time`/`category` 映射番号/日期/时长/标签，`main_p` 段落过滤商店通告与中文/法文块并还原 `<br>` 换行，封面用受控 `HEAD` 探测候选，覆盖搜索/URL/片段，经夹具验证；**Babepedia 1 规则已完成（阶段 3-C 第十六支）**：手写演员传记表脚本，`Born:`/`Died` 行经 `following-sibling` 解析日期、旗帜 ISO 国家码、枚举映射肤色/眼色/发色、三围拼接、社交链接与首个画廊图为 `image`，覆盖演员搜索/URL，经夹具验证；**Fit18 1 规则已完成（阶段 3-C 第十七支）**：手写双站点脚本，Fit18 走 `filters.slug.$eq` JSON API（影片/演员），Thicc18 影片走带 `argonath-api-key` 的 GraphQL `FindVideo`、演员走 `card info` 声明式页面，覆盖媒体/演员 URL，经夹具验证；**AnimeCharactersDatabase 1 规则已完成（阶段 3-C 第十八支）**：手写演员档案脚本，派生 `NOTABOT` Cookie，左/右表格解析国籍/生日/三围/身高/性别/眼色/发色，搜索经 `character_q` 补作品名并对缺失项逐条回退，覆盖演员搜索/URL，经夹具验证；**KB Productions 1 规则已完成（阶段 3-C 第十九支）**：手写多站点 Next.js 脚本，解析 107 个站点 `__NEXT_DATA__` 的 `props.pageProps`（`content`/`video` 双结构与 `#related` 片段），内嵌 `studio_map`/`tour_domain`/`US_states`/`demonyms` 等上游常量，覆盖媒体/演员 URL，并将 group 资源、字节嗅探封面、旧链接重定向与 `torso_variant` 记录为限制，经夹具验证；**AnalVids 1 规则已完成（阶段 3-C 第二十支）**：手写三站点 HTML 脚本（`analvids.com`/`pissvids.com`/`bustyworld.com`），覆盖声明式 XPath 场景（标题后缀修剪、日期、`dots` 过滤简介、演员/片商/标签、`data-poster` 封面）与演员（姓名/性别枚举/国籍/规范链接/头像），并把上游 `sceneByFragment` 的 autocomplete 解析器接入 `media.fragment`（标题取番号 → `api/autocomplete/search` → 首条 `scene` 项 URL → 抓取该页），经夹具验证；**MilfVR 1 规则已完成（阶段 3-C 第二十一支）**：手写脚本把上游 `sceneByName` 接入 `media.search`（首页 `csrfst` Cookie 复制为 `x-csrf-token` + `Cookie` 头后查 `suggest.json`），`sceneByQueryFragment` 的声明式场景页抓取接入 `media.url`（标题/日期/简介/标签/演员/封面改写/片商），覆盖 MilfVR 家族 4 站点，经夹具验证；**RealityLovers 1 规则已完成（阶段 3-C 第二十二支）**：手写脚本调用 `engine.<domain>/content/` JSON API，将 `sceneByURL`/`sceneByName`/`sceneByQueryFragment` 与 `performerByURL` 分别接入 `media.url`/`media.search`/`media.fragment`/`performer.url`，静态免责 Cookie 改请求头，覆盖 RealityLovers 网络 4 站点，经夹具验证；**PremiumBukkake 1 规则已完成（阶段 3-C 第二十三支）**：手写脚本从任一输入链接推导 tour/members/free 三兄弟链接，抓取游览页场景（标题/简介/封面/番号/日期/标签/演员），并以免费站 JSON-LD 补齐缺失字段，经夹具验证；**NastyClub 1 规则已完成（阶段 3-C 第二十四支）**：手写 CSV 源脚本，抓取 `https://<domain>/api/feed` 并按频道 feed 的 `id` 反查场景所属频道（优先输入主机），`sceneByURL` 走枢纽 feed 并以场景页 XPath 回退，`sceneByName` 按标题相似度/子串排序取前 10，`sceneByQueryFragment`/`sceneByFragment` 按标题相似度 ≥ 0.9 解析，`difflib.SequenceMatcher` 以 Ratcliff/Obershelp 比率重实现，经夹具验证；**MarsMedia 1 规则已完成（阶段 3-C 第二十五支）**：手写共享 NATS 游览 JSON API 脚本，按 `x-nats-cms-area-id` 区分 11 站点，`content/page`/`config`/`sets`/`data-values` 发现内容，`sceneByURL`/`sceneByName`/`sceneByQueryFragment` 接入 `media.url`/`media.search`/`media.fragment`（旧式 `updates` 链接去前缀按标题回退搜索），`galleryByURL` 与 `performerByURL`/`performerByName` 接入图库/演员，片商属网络时追加 `Mars Media` 父级，经夹具验证；**BellesaPlus 1 规则已完成（阶段 3-C 第二十六支）**：手写 `bellesa.co` REST 视频 API 脚本，仅接受 Bellesa 原创系列，高级视频的 HTTP 402 正文在沙箱 `allow_not_found` 下仍可读取，标签替换/过滤与片商父级双公司映射，经夹具验证；**CathysCraving 1 规则已完成（阶段 3-C 第二十七支）**：手写会员站点场景页脚本，站点 Cookie 经共享 `cookie_config_schema` 注入，封面取自 iframe 子页、日期取自 `Added -` 索引表、演员页名经 28 条映射补全，记录 data-URI 封面/月度日期/片段 urls 分支等限制，经夹具验证；**ExploitedTeens 1 规则已完成（阶段 3-C 第二十八支）**：手写会员站点场景页脚本，整段 `Cookie` 头经共享 `cookie_config_schema` 注入并校验 `setup1_PSLOGIN`/`eteens`，标题/简介/演员与搜索结果页日期解析，年龄标签与 `Members Only`，记录 poster 保留原 URL 与片段 urls 等限制，经夹具验证；**GloryHoleSwallowMembers 1 规则已完成（阶段 3-C 第二十九支）**：手写会员站点场景页脚本，Cookie 头追加 `warn=true`，`VIP`/`Estimated Date` 标签与评论日期修正、`/tour/` 封面改写、下载文件名公共前缀番号，记录无 Cookie 公开链接 HEAD 探测无法复现等限制，经夹具验证；**Tokyohot 1 规则已完成（阶段 3-C 第三十支）**：手写双站点脚本，公开 `tokyo-hot.com` 产品页声明式 XPath 映射 `media.url`、`my.tokyo-hot.com` 会员页 `lxml` 结构（标题/片商/标签/日期/简介/封面/演员页补名头像）映射 `media.url` 的 `my.` 分支与 `media.fragment`（标题番号经 4 条正则提取后搜索 `product/?q=`），封面与演员头像不作 base64 内嵌、演员身高体重三围因模型无字段丢弃，经夹具验证；**PornoLab 1 规则已完成（阶段 3-C 第三十一支）**：手写论坛帖场景页脚本，以 `span.post-b` 标签锚点复刻 bs4 `following-sibling::node()` 兄弟字段遍历，映射标题/片商/番号/导演/标签/演员与 `Описание` 简介，解析前剥离 `sp-wrap`/`post-hr` 片段，记录片段需 urls、group/外部网址/别名等限制，经夹具验证；**IFeelMyself 1 规则已完成（阶段 3-C 第三十二支）**：手写脚本合并声明式 `sceneByURL`/`sceneByName`/`sceneByQueryFragment`/`performerByName` 与 Python `sceneByFragment` 文件号检索，`media.url` 将封面 URL 改写为 `flash_player` 播放页并复刻 `utf8AsCp1252` Windows-1252 标题修复，`media.search` 按 `data-scene-id` 去重并跳过相册预览行，`media.fragment` 按艺人 id 分页依据封面尾部找回场景，`performer.search` 按 `f/m` 前缀判性别，覆盖媒体搜索/链接/片段与演员搜索，记录片段 urls 分支、group 资源等限制，经夹具验证；**FantiaJp 1 规则已完成（阶段 3-C 第三十三支）**：手写脚本以首页 `set-cookie` 重放复刻 `requests.Session` Cookie、注入 `csrf-token` 头，`api/v1/posts/<id>` JSON 映射场景（标题/简介/封面/日期/标签/演员/片商）与图库，父级 `Fantia` 与多图头像等限制已记录，经夹具验证；**AEBN 1 规则已完成（阶段 3-C 第三十四支）**：手写脚本合并声明式 `performerByURL` 与 Python `sceneByURL`，静态 `ageGated` Cookie 改请求头，`movie_page_url` 归一化含 ManSurfer 题材分发，电影页与 `#scene-N`/`#rl_N` 章节解析，演员性别/种族映射与身高体重括注解析（`groupByURL`、`production_date` 子请求、Cast 演员 URL 与片段 groups 记录为限制），经夹具验证；其余独立/小簇与 PowerShell 迁移待后续批次 |
| 4. 特殊驱动 | 评估并实现需要的浏览器或特殊 HTTP 宿主能力 | 声明依赖的来源在真实驱动下通过验证；普通 HTTP 不能冒充等价实现 | 部分完成：已实现真实 CDP 浏览器宿主（`src/browser.rs`，sandbrowser 复用或 `CDP_URL` 直连），17 条 `useCDP: true` 规则（12 条声明式重新生成 + 5 条手写）改为浏览器取页并通过夹具；管理接口 `GET /admin/browser`、`POST /admin/browser/restart`。其余 30 条 `driver.useSurf` 规则待评估，普通 HTTP 仍不得冒充 |
| 5. 非影视类型 | 实现演员、图库、图片模型、接口及前端入口 | 不丢失类型语义，保留来源身份、分页、关联关系和访问状态 | 已完成：`Performer`/`Gallery`/`Image` 独立模型与校验、`normalize_resource` 按资源路由、`/performer/*`、`/gallery/*`、`/image/*` 及 `/api/v1` 别名；前端提供资料类型切换，演员走关键词搜索，图库/图片走链接或片段查询，详情保留身份、关联与访问状态 |
| 6. 分批发布 | 更新来源包、来源文档、许可证、覆盖记录和上游更新流程 | 全量规则有可执行实现或公共依赖覆盖，完成最终验收 | 未开始 |

阶段 1 的资源类型与入口设计必须先覆盖全部目标；阶段 5 是对应实现和验证，不是届时才决定是否纳入非影视来源。浏览器依赖与声明式/命令式分类交叉，相应操作在阶段 4 完成前保留为阻塞状态。

### 4.1 声明式转换

先实现可验证的共同能力，再按规则实际使用情况扩展：

1. 解析 YAML 别名和公共规则，保留上游路径、提交与哈希；构建工具使用的 YAML 解析器不进入脚本运行依赖。
2. 处理 XPath 上下文、属性、文本、变量和节点顺序。只有能证明等价时才改写为 CSS，否则提供受控 XPath 宿主能力（已实现于 [xpath.rs](../src/xpath.rs)，经 `xpath`/`xpath_text` 暴露；转换器已接入 `sceneByURL` 与 `sceneByFragment` 的 `scrapeXPath` 映射，并按 URL 片段分派多 scraper 规则）。
3. 覆盖实际使用的 GJSON 路径、数组与筛选语义，不能静默跳过不认识的表达式。
4. 处理 replace、parseDate、map、拼接、拆分、单位转换、subScraper 和内嵌 JavaScript。正则、替换分组与日期语义需要逐项比较。`subScraper`（异步二次请求并递归后处理）与内嵌 `javascript`（收集为 `JS_STEPS`）已接入，`replace` 重写出的静态目标主机会补入 `manifest.domains`；单位换算待后续批次。
5. 转换请求 URL、参数编码、分页、驱动头与配置。公开规则中的配置占位值不能当作有效凭据发布。
6. 生成脚本、配置声明与测试清单；发现不支持的语义时停止该项发布，登记具体原因。

subScraper 请求继续受单次执行的请求数、总时限和响应大小限制。新增解析器也要沿用受控输入边界，不能从 XML 等格式隐式加载网络或本地文件。

### 4.2 Python、PowerShell 与特殊驱动

161 份规则包含 script 动作；164 个 Python 文件还包含共享库。应先建立入口到共享模块的依赖关系，再按 API 家族迁移，避免逐文件重复实现同一请求与映射逻辑。

逐项处理鉴权、分页、详情补充请求、HTML/JSON 解析、日期、错误条件与结果身份。原实现依赖文件名或已有元数据的，改为显式片段输入；原实现涉及本地媒体扫描、写库或其他管理功能的，分别记录其与本项目资料接口的关系，不在迁移时隐式执行。

CDP 与 Surf 不等同于解析规则。浏览器可否作为受控宿主能力、如何配置与部署，需要在阶段 1/4 落定；在此之前相应操作不算完成。账号登录、验证页、限流和网络解析失败保留真实错误，不能用推荐内容或空列表包装成成功。

### 4.3 AyloAPI 共享客户端（已完成）

35 份 site 包装脚本（Babes、Brazzers、Mofos 等）复用的都是上游 `scrapers/AyloAPI/scrape.py`，因此先把公共行为实现为 `@media/core` 的 `aylo` 客户端，再由 `tools/stash_aylo.mjs` 为每个 site 生成 `scripts/stash_<id>.js`。每个 site 仅在生成器里声明 host、搜索域名标号、图库/演员能力与后处理函数；生成脚本只含 `manifest`、少量 site 专用 helper 和 `CONFIG`。

共享行为与上游一致：

- 令牌发现：先请求 `https://www.<label>.com`，从 `set-cookie` 的 `instance_token` 或页面中的 `"jwt":"eyJ..."` 取得实例令牌；随后带 `Instance`/`User-Agent`/`Origin`/`Referer` 头查询 `https://site-api.project1service.com`。
- 场景：`GET /v2/releases/{id}`（trailer 走 `parent`），演员：`GET /v1/actors/{id}`，搜索：`/v2/releases?search=…&type=scene` 与 `/v1/actors?search=…`，片段按标题/文件名/编号相似度匹配。
- 映射：编号→`catalog_number`，时长→`runtime`，片商/演员→`production_companies`/`credits`，标签按上游 21 个性别特定 ID 覆盖，图片去除 `/m=` 缩放参数。
- 站点后处理（改名、域名替换、路径改写、结果过滤、专属 URL 构造）通过每个脚本的 `CONFIG` 函数注入，与各 `.py` 的 `postprocess` 逐一对齐。

已知限制（在对应脚本头部与验证记录中注明，不伪装为成功）：

- **group 资源**：本项目没有 group 模型与接口，`groupByURL` / `movie-from-url` 不迁移，涉及的影片/剧集合集入口暂缺。
- **HEAD 重定向**：上游对 BangBros `/video`、GayWire `/h1/video`、LetsDoeIt `/watch/`、MyPervyFamily/TouchMyWife `/en/video/` 发送 HEAD 跟随重定向以规范旧链接；运行器不暴露重定向后的最终 URL，无法等价实现。由于这些 URL 仍包含目标 ID，按 ID 查询的主流程不受影响，但旧链接改写后的最终态与其不同。
- **媒体详情**：Aylo 上游没有“按 ID 详情”操作，故这些脚本不声明 `media.details`，只提供 `search`/`fragment`/`url`。

### 4.4 Altwolia 共享客户端（已完成）

34 份 site 规则（Evil Angel、Wicked、Adult Time、VirtualRealPorn 等）复用上游 `scrapers/Altwolia/scrape.py` 的 Algolia 索引客户端。公共行为实现为 `@media/core` 的 `altwolia` 与 `vrp` 客户端，`tools/stash_altwolia.mjs` 为每个 site 生成 `scripts/stash_<id>.js`：生成脚本只含 `manifest`、site 专用后处理 helper 与 `CONFIG`，Algolia 查询、令牌发现、记录转换和模型映射全部在共享客户端内。

共享行为与上游一致：

- 令牌发现：请求 site 首页，从 `window.env = {…};` 解析 `api.algolia.applicationID`/`apiKey`（VirtualRealPorn 改用 `data-algolia-app-id`/`data-algolia-search-key` 属性）；随后 `POST https://<app>-dsn.algolia.net/1/indexes/<index>/query`，带 `X-Algolia-Application-Id`/`X-Algolia-API-Key`/`Origin`/`Referer`/`User-Agent`。
- 索引：`all_scenes`（`clip_id`）、`all_photosets`（`set_id`）、`all_actors_latest_desc`（`actor_id`）；片段与搜索按标题/日期/导演/简介相似度排序。VirtualRealPorn 网络按每个站点各自的 `vrn_<site>_videos`/`_models` 索引扇出查询。
- 映射：编号→`catalog_number`、时长→`runtime`、分类/内容标签→`genres`、演员→`credits`、图片经 `images03-fame.gammacdn.com` 与 `transform.gammacdn.com` 还原。
- 站点后处理（片商改名/父级、伙伴频道 studio、URL 构造与改写、`append_scene_number` 拼接场景号、retired 站点补自有 URL）逐一对齐各 `.py`/`.yml` 的 `postprocess`。

已知限制（在脚本头部与验证记录中注明，不伪装为成功）：

- **group/movie 资源**：本项目没有 group 模型，`movieByURL`/`groupByURL` 与影片、剧集合集入口不迁移。
- **`has_own_site` 简化**：上游用 HEAD 跟随重定向判断子站是否仍在线；运行器不暴露重定向后最终 URL，故改为生成器内显式维护的 `config.retired` 名单，等价性以该名单为界。
- **跨站补充**：部分站点上游会跨站拉取发行日期或从 `own_site` 二次补全（如 NextDoor 的 own-site 演员链接），需要时改为单站点查询，跨站补充不再执行。
- **通配 Algolia 主机**：`<app>-dsn.algolia.net` 通过 manifest 的 `*.algolia.net` 通配白名单放行；首页令牌若发生跨源重定向，受运行器同源重定向限制可能失败并保留真实错误。

### 4.5 FAKNetwork 共享客户端（阶段 3-C 首支，已完成）

FaKings、MadLifes、Nigged、PepePorn、PornerMates 五份站点规则都是 `scrapers/FAKNetwork/scrape.py` 的薄包装。公共行为实现为 `@media/core` 的 `faknetworks` 客户端，`tools/stash_faknetworks.mjs` 用 `python3` 的 `ast` 从上游 `scrapers/FAKNetwork/sites.py` 提取静态表，只为每个产品嵌入它需要的 `slug_index` 与 `studio_map` 切片，生成 `scripts/stash_<id>.js`。

共享行为与上游一致：

- `GET https://api.faknetworks.com/v1/public/videos/{slug}?lang=` 取详情；`GET /v1/search?query=&product=&lang=en&limit=10` 取搜索；`GET /v1/categories?product=&lang=&page=1&take=1000` 建编号→标题标签表（按 `product|lang` 缓存于单次执行）。
- 字段映射：`title`/`date`/`filename`→编号、描述去 HTML；分类经标签表回退原名；演员含 `almacen.fakings.com` 头像与 `actrices-porno`/LoverFans 链接；`serie.slug` 经切片表解析片商（含父级）。
- 封面按上游候选顺序（`screenshot` → `portada_<profile>` → 播放器 `listado_horizontal_`）对前几项发 HEAD，取首个 200，否则回退最后一个。
- 片段：优先按 `ctx.url` 查询，否则把 `catalog_number` 当作 `/video/{code}` 的 slug 再查（上游同义）。

已知限制（脚本头部与验证记录同步）：

- **改名 slug 恢复**：上游在 404 时读取旧 URL 的重定向 `Location`（或 Next.js `NEXT_REDIRECT` 摘要）取新 slug；运行器跟随重定向但不暴露最终 URL，故该恢复路径不迁移，旧链接将返回“未找到匹配的场景”。
- 本项目无 group 资源；五份上游 `.yml` 仅声明 `sceneByURL`/`sceneByName`/`sceneByQueryFragment`/`sceneByFragment`，不涉及 group，无额外丢失。

### 4.6 独立 REST/JSON 脚本（阶段 3-C 第二支，已完成）

两只无共享库的单站点脚本各自手写为 `scripts/stash_<id>.js`，仅导入 `@media/core` 的 `http`/`json`/`item`/`parse_date`/`clean`：

- `scripts/stash_fetishkitsch.js`：`sceneByURL`。抓取页面后从 Next.js `__NEXT_DATA__` 提取 `props.pageProps.post`；`title`/`tags`/`people` 下划线转空格，`publishDate` 按 `Jan 2, 2006` 转日期、`shootCode`→编号、`videoLength`→时长、`videoThumbnail`→封面，片商固定 FetishKitsch。缺 payload 抛错。
- `scripts/stash_williamhiggins.js`：`sceneByURL`。按 URL 解析 `host` 与 set ID（六个合作站点），走 `/api/set/data?setid=` 取数据、`/api/set/more-info?id=` 弹窗用正则取演员（按名去重）；`DD/MM/YYYY` 日期、`videoduration_min/sec` 求秒数、相对封面补全域名、`category_name` 前缀标题并作为标签。

已知限制（脚本头部与验证记录同步）：

- FetishKitsch 的 `production_date`（拍摄日期）在本项目媒体模型中没有对应字段，丢弃。
- Williamhiggins 的片商层级只保留子片商名，父级（`William Higgins`）在本项目 `production_companies` 模型中没有 parent 字段，丢弃。

### 4.7 Redgifs 匿名令牌 JSON API（阶段 3-C 第三支，已完成）

`scripts/stash_redgifs.js` 手写自上游 `Redgifs.py`，覆盖 `sceneByURL`/`sceneByName`/`sceneByFragment`/`sceneByQueryFragment`（媒体）与 `imageByURL`/`imageByFragment`（图片）。`GET https://api.redgifs.com/v2/auth/temporary` 取匿名令牌（单次执行内缓存），随后带 `Authorization: Bearer` 访问 `GET https://api.redgifs.com/v2/gifs/{id}?users=yes`；ID 统一转小写。`createDate`（unix）转日期、`description`→简介、`tags`→标签、`duration` 四舍五入为秒、`urls.poster`→封面；`user.name` 作片商、`socialUrl*` 汇总为演员链接，`username` 与 `name` 不同时追加为第二个演员。找不到 GIF 时媒体入口抛错、搜索返回空列表。

已知限制（脚本头部与验证记录同步）：

- 片段输入只提供 `title`/`catalog_number`/`filename`/`fingerprint`，不含上游读取的 `urls`/`files` 数组；ID 提取改为在这些字段上做 `redgifs.com/watch/<id>`、`Redgifs_<id>`、`[...]` 匹配，再回退到最长的三个字母单词。
- Redgifs 记录没有标题，媒体与图片都以 GIF ID 作为显示标题。
- 匿名令牌不落盘缓存，每次调用重新申请。

### 4.8 MilitaryClassified、VNAGirls HTML 场景脚本（阶段 3-C 第四支，已完成）

两只无共享库的 `sceneByURL` HTML 脚本手写为 `scripts/stash_<id>.js`，仅导入 `@media/core` 的 `http`/`xpath`/`item`/`absolute`/`clean`/`parse_date`：

- `scripts/stash_militaryclassified.js`：从 `#BodyContainer` 首个 `<h4>` 取 slug，再以 `ClassicSearch.pl?search=<slug>` 搜索页取 `RecruitBoxText` 文本并按 slug 前缀精确匹配（否则回退首条），据 `/` 后描述与 `-` 分隔的演员词构造标题（单演员带编号、多演员以 `&` 连接）。发布日期取 `MovieBlurb > .Right` 的 `YYYY-MM-DD`；简介取 `HOW IT WENT DOWN` 之后的同级 `<p>`；封面取 `<video poster>` 经 `absolute` 补全；演员由 slug 解析（`BUKAKKE` 跳过，单字母连写、`TJ`/`JJ` 大写），片商固定 Military Classified、导演 Rob Navarro。
- `scripts/stash_vnagirls.js`：覆盖 32 个 VNA 站点。从 `customcontent` 取 `<h1>` 标题（回退 `<head><title>`），`customhcolor2` 简介经嵌套 `<h3>/<h4>` 剔除、`<br>` 转空格后折叠空白；`date-and-covers` 的 `.date` 文本按 `January 2 2006` 解析；演员取首个 `<h3>`（剔除嵌套 `<h4>` 文本）逗号切分，标签取首个 `<h4>`；封面优先 `sd3.php?show=file` 内联图，否则由 `trailer_<id>` 拼 `/sd3.php?show=file&path=/videos/<id>/thumb_1.jpg`，相对资源按页面 origin 补全；站点根域映射片商。

已知限制（脚本头部与验证记录同步）：

- MilitaryClassified 上游把封面抓取后转 base64 data URI 以绕过防盗链；本服务只回传 URL，`poster_path` 保留原始封面链接。
- MilitaryClassified 上游设置 `director` 字段；本模型无导演字段，导演作为 `credits.crew`（job `Director`）保留。
- VNAGirls 上游为每个站点挂 `{name: VNA Girls}` 片商父级（两站除外）；本模型 `production_companies` 无 parent 字段，父级丢弃，仅保留子片商。
- VNAGirls 上游用 lxml `drop_tree()` 移除简介/演员/标签中的嵌套标题；本移植在原始标记上用正则等价剔除，再折叠空白（`item()` 亦会扁平化简介空白）。

### 4.9 SARJ-LLC MetArt Network JSON API（阶段 3-C 第五支，已完成）

单一 `scripts/stash_sarj_llc.js` 接管两份上游规则：命令式 `SARJ-LLC/SARJ-LLC.yml`（Python `SARJ-LLC.py`）与声明式 `SARJ-LLC-JSON.yml`。脚本仅导入 `@media/core` 的 `clean`/`http`/`item`/`query`，直连 MetArt Network JSON 端点：

- URL 形态 `/<model>/<slug>/movie/<date>/<NAME>`（或 `gallery`）取末两段为日期与名称，`GET /api/movie|gallery?name=..&date=..`；图库端点未命中时回退电影端点。
- 场景搜索走 `https://metartnetwork.com/api/search-results?searchPhrase=..&sortBy=relevance`，按 `type==="MOVIE"` 去重 `item.path` 分页收集；演员搜索同理取 `type==="model"`。
- 演员 URL 由 slug 还原姓名，`GET /api/model?name=..&order=DATE&direction=DESC`。
- `siteUUID` 经 17 项映射得到片商名与站点域，用于 `homepage`、封面 CDN 前缀 `https://cdn.metartnetwork.com/<uuid><path>` 与片商。

已知限制（脚本头部与验证记录同步）：

- 片段入口不迁移：本服务片段体仅含 `title`/`catalog_number`/`filename`/`fingerprint`，而上游片段依赖 `urls`/`date`。
- 上游场景 `director` 与图库 `photographer` 无对应字段：导演降级为 `credits.crew`（job `Director`），图库摄影师丢弃。
- 上游把各站点嵌套在 "MetArt Network" 父级片商下；`production_companies` 无 parent 字段，仅保留子片商名。
- 本模型无演员标签列表，上游演员标签丢弃。
- 声明式 `SARJ-LLC-JSON.yml` 的演员头像用 `cdn77.metartnetwork.com`，本脚本沿用 Python 规则的 `cdn.metartnetwork.com`。

### 4.10 ModelCentroAPI 商店 JSON API（阶段 3-C 第六支，已完成）

单一 `scripts/stash_modelcentroapi.js` 手写自 `scrapers/ModelCentroAPI/ModelCentroAPI.py`，覆盖上游 99 个站点（`.com` 与 `.xxx/.net/.me/.art/.club` 混合）。仅导入 `@media/core` 的 `dig`/`http`/`item`/`query`，直连各站 `/sapi/` JSON 端点：

- 从站点首页（回退场景页）的 `_fox_init` 脚本块提取 `ah`（反转后）与 `aet` 两段 API 标识，拼成 `https://<host>/sapi/<key1>/<key2>/<method>?...`，带浏览器 UA 与站点 Referer。
- `/scene/<id>` 走 `content.load`；`/product/<id>` 走 `Store.getProductList`（带 `fields[...]` 取内容），无 `publishDate` 时再发一次不带字段的 `Store.getProductList` 取 `listedAt` 作为发行日期。
- 演员经 `model.getModelContent` 的 `stageName` 取得，并按站点白名单补 `fixed_performers`；标签为内容 `alias` 加站点白名单 `default_tags`（`rexringoxxx.xxx` 的整串标签按空格拆分）；片商经 `studio_map`，缺省用站点名。
- `manifest.domains` 为 99 站点的裸域与 `www.`（198 项）；能力为 `media: ["url"]`，`default_enabled: false`。

已知限制（脚本头部与验证记录同步）：

- 只迁移 `sceneByURL`：上游无其它入口。
- 上游将 API 标识缓存到磁盘 24 小时；本服务沙箱无跨请求状态，每次执行重新提取。
- 运行器不跨源跟随重定向；裸域与 `www.` 互相跳转的站点需传入实际提供服务的域名。
- 上游在 API 无标题时返回空标题；本模型要求非空标题，故此类场景抛错而非返回空名。

### 4.11 Fundorado 视频云 JSON API（阶段 3-C 第七支，已完成）

单一 `scripts/stash_fundorado.js` 手写自 `scrapers/Fundorado/Fundorado.py`，覆盖上游 49 个站点（`Fundorado.yml` 的 `/<host>/video/` 入口与 Python `OWN_SITES` 并集）。仅导入 `@media/core` 的 `dig`/`http`/`item`/`query`，直连 `https://api.fundorado.com`：

- URL 正则 `^https?://(?:www\.)?([\w.-]+)/video/(\d+)` 取站点与视频 ID，`GET /api/videodetail/<id>` 取 `video` 对象；`video` 缺失或 `id` 为空则抛错。
- 片商优先按 `labels` 命中 `LABEL_STUDIOS`，否则按 `OWN_SITES[host]`；均未命中且存在 `studio_id` 时调用 `GET /api/meta/studiobyids?ss=<id>` 取名称；`collection_id == 2` 或 `LABEL_SITES` 命中时改写规范站点用于 `homepage`。
- 发行日期取 `publication_date`，按上游语义加 2 小时（阿姆斯特丹午夜，欧洲夏令时下落在 UTC 前一日 22:00/23:00）后取 UTC 日期；1970 年前忽略。
- 封面依次取 `artwork`/`artwork_f16`/`cover` 的 `original` 或 `large`，相对路径补 `https://s01.uni73d.net` 前缀。
- `manifest.domains` 为 49 个站点的裸域与 `www.`（98 项）加 `api.fundorado.com`；能力为 `media: ["url"]`，`default_enabled: false`。

已知限制（脚本头部与验证记录同步）：

- 只迁移 `sceneByURL`；上游无搜索与详情入口。
- 上游把 `studio_id` 名称缓存到磁盘 `studio_cache.json`；本服务沙箱无跨请求状态，每次执行按需重查。
- 上游把网络站点嵌套在父片商下；`production_companies` 无 parent 字段，仅保留子片商名。
- 批量迁移的旧视频仅有发行年份（如 `2019`）而无完整日期；本模型要求 `YYYY-MM-DD`，故此类视频不输出日期。

### 4.12 AMAMultimedia release JSON API（阶段 3-C 第八支，已完成）

单一 `scripts/stash_amamultimedia.js` 手写自 `scrapers/AMAMultimedia/scrape.py`，覆盖 `AMAMultimedia.yml` 的 40 个站点。`studio_hierarchy` 常量表由上游 Python AST 直接抽取生成。仅导入 `@media/core` 的 `dig`/`http`/`item`：

- URL 末段为 slug，`GET https://<host>/api/releases/<slug>` 并带 `x-site: <host>` 头；非 `HOSTS` 主机拒绝。
- 片商 slug 取 `site.slug`（命中层级表）否则 `sponsor.cachedSlug`；命中层级表时用子站名，否则用 `sponsor.name`；父网络因 `production_companies` 无 parent 字段丢弃。
- 规范 URL 由 slug→站点前缀表生成（Fuck You Cash 去连字符、PORN+/Porn Pros 归并到网络域、Gay Room 前置 `gayroom` 再列子站）；本模型只保留首个 homepage。
- 日期取 `releasedAt` 前 10 位（非 ISO 前缀时按 Date 解析取 UTC 日期）；封面依次取 `posterUrl`/`thumbUrl`/`thumbUrls[]` 中首个带路径的 URL 并去掉查询串；标签下划线转空格；演员取 `actors[].name`。
- `manifest.domains` 为 40 站点的裸域与 `www.`（80 项）；能力为 `media: ["url"]`，`default_enabled: false`。

已知限制（脚本头部与验证记录同步）：

- 只迁移 `sceneByURL`：上游无搜索与详情入口。
- 上游记录的演员性别在本模型 `credits.cast` 无字段，丢弃。
- 上游对跨站影片输出多个站点 URL；本模型仅保留单个 homepage。

### 4.13 AuntJudys HTML 场景页（阶段 3-C 第九支，已完成）

单一 `scripts/stash_auntjudys.js` 手写自 `scrapers/AuntJudys/AuntJudys.py`，覆盖 `auntjudys.com` 与 `auntjudysxxx.com` 两个站点。仅导入 `@media/core` 的 `clean`/`http`/`item`/`xpath`：

- 直接 `GET` 场景页（固定桌面 `User-Agent`）；非 `HOSTS` 主机拒绝。
- 标题取 `//span[@class='title_bar_hilite']/text()` 末项；日期取 `//div[contains(@class,'update_date')]/text()[1]` 的 `MM/DD/YYYY` 并补零为 `YYYY-MM-DD`；简介取 `//span[@class='update_description']/text()` 末项；演员取 `//p/span[@class='update_models']/a/text()[1]`；标签取 `//span[@class='update_tags']/a/text()`。
- 片商按主机判定：`auntjudys.com` 为 `Aunt Judy's`，否则 `Aunt Judy's XXX`。
- 图片/编号发现：从首个模型链接出发，最多 50 跳，匹配 `//div[a[@href='<scene-url>']]` 后取 `@data-setid` 为 `catalog_number`、`./a/img/@src0_4x` 拼成绝对地址并把 `-4x` 换成 `-full` 作为 `poster_path`；未命中时沿 `//a[@class='pagenav' and span[text()='>']]/@href` 翻页；整个发现过程任一步失败都吞掉并保留场景元数据。
- `manifest.domains` 为 2 站点的裸域与 `www.`（4 项）；能力为 `media: ["url"]`，`default_enabled: false`。

已知限制（脚本头部与验证记录同步）：

- 只迁移 `sceneByURL`：上游无搜索与详情入口。
- 上游把模型画廊相对链接原样传给 `urllib`（通常会因缺少 scheme 失败）；本端口以页面 origin 解析成绝对地址后再请求，属必要修复。
- 分页发现上限 50 跳以约束工作量；超限或失败时编号/封面留空，不影响场景元数据。

### 4.14 AVMoo 三站点 JSON API（阶段 3-C 第十支，已完成）

单一 `scripts/stash_avmoo.js` 手写自 `scrapers/AVMoo/AVMoo.py`，覆盖 `avmoo.shop`（前缀 `jav`）、`avsox.click`（`javu`）、`avheat.shop`（`wav`）三个同源站点。仅导入 `@media/core` 的 `http`/`item`：

- URL 正则解析 `https://<host>/<lang>/<kind>/<id>`；`kind` 为 `movies`（场景）或 `actresses`（演员）；`lang` 经 `en/ja/zh/cn/tw` 映射，未知回退 `en`；非三站点主机或种类不匹配即抛错。
- 通过 `POST https://<host>/<prefix>/data/api/<method>` 并带 `Content-Type: application/json`、JSON body：场景 `getMovie {movieId}`，演员 `getStar {starId}`；响应须 `code==200`，否则抛错。
- 多语言 `_text` 依次取 `<field>_<lang>`/`<field>`/`<field>_en`/`<field>_ja` 首个非空；别名取所有 `starName_*` 非空值去掉所选后排序逗号连接。
- 场景映射：标题、番号 `movieFanHao`、简介、`releaseDate`、时长（`length>1` 时分钟×60 作 `runtime`）、封面（`posterLarge`，`jp.netcdn.space`→`pics.dmm.co.jp`，含 `nowprinting` 丢弃）、片商、导演入 `credits.crew`、标签、演员入 `credits.cast`（名+头像）。
- 演员映射：名字、`urls`/`id` 为 `https://<host>/<lang>/actresses/<id>`、别名、生日、身高（`size.T` 整数）、三围（`size.B/C/W/H` 齐备时 `Bcup-W-H`）、头像。
- `manifest.domains` 为三站点裸域与 `www.`（6 项）；能力为 `media: ["url"]`、`performer: ["url"]`，`default_enabled: false`。

已知限制（脚本头部与验证记录同步）：

- 本项目无 group 资源，`groupByURL` 不迁移。
- 上游在场景演员内嵌套完整演员档案；本模型 `credits.cast` 仅存名字与头像路径，其余细节丢弃。
- 上游不设演员性别；本端口留空（模型允许 `gender` 为空）。

### 4.15 Got2Pee HTML 场景页（阶段 3-C 第十一支，已完成）

单一 `scripts/stash_got2pee.js` 手写自 `scrapers/Got2Pee/Got2Pee.py`，覆盖 `got2pee.com`。仅导入 `@media/core` 的 `clean`/`http`/`item`/`xpath`：

- 仅移植 `sceneByURL`（上游无搜索）；非 `got2pee.com` 主机抛错。
- 场景页取 `//h1` 作标题、`//div[@class='video-trailer']//img/@src` 作封面（相对地址以站点根解析为绝对）、`//div[@class='movie-description']/text()` 拼接作简介、`//div[@class='movie-data']/strong[.='Duration:']/following-sibling::text()[1]` 按 `(\d+)' (\d+)''` 求 `runtime`（分×60+秒）、`//span[@class='tags-list']//a/text()` 去前导 `#` 作标签、片商固定 `Got2Pee`。
- 日期仅存在于“相关视频”列表：上游用固定绝对 XPath `.../div[12]/section/.../div[1]/a/@href` 与对应 `.../div[2]/span[2]/text()`；本端口重放该绝对路径，遍历相关页至多 10 跳，命中主场景 URL 时取对应日期，`Oct 9, 2017` 之类格式解析为零填充 ISO；任何失败（标记漂移、请求错误）仅省略日期，不丢其它元数据。
- 主场景页只取一次并复用于日期遍历（上游会重新抓取）。
- `manifest.domains` 为 `got2pee.com` 与 `www.`（2 项）；能力为 `media: ["url"]`，`default_enabled: false`。

### 4.16 RealJamVR 场景/图库/演员综合（阶段 3-C 第十二支，已完成）

单一 `scripts/stash_realjamvr.js` 手写自 `scrapers/RealJamVR/RealJamVR.py`（`sceneByName`）与 `RealJamVR.yml`（声明式 `sceneByURL`/`galleryByURL`/`performerByURL`），覆盖 `realjamvr.com` 与 `porncornvr.com`。仅导入 `@media/core` 的 `clean`/`http`/`item`/`json`/`parse_date`/`query`/`xpath`：

- 搜索：`POST https://realjamvr.com/search/` 表单 `search=<keyword>`，取 `scenes[]` 每项 `{name, static_url, image}` 映射为媒体摘要（homepage `https://realjamvr.com/scene/<static_url>`）。
- 场景：`//h1` 标题、`application/ld+json` 的 `VideoObject.uploadDate` 前 10 位作日期、`actor[].name` 作演员、`//title` 经 `(.*)\| ([^|]+VR)$` 取片商、`collapse-content` 作简介、`#video-player//@poster` 封面（补源站原点）、`//a[starts-with(@href,'/scenes') and @class='tag']` 与 `//div[not(@class)]/div[@class='specs-icon']` 作标签（`\d+:\d+:\d+` 改写为 `Virtual Reality`）。
- 规范 URL：`address.png` 的 `alt` 与 `a.btn.btn-m1` 的 `href` 以 `|` 连接后按 `(.+)\|.+\?next=(.+)` 改写为 `https://<alt>.com<next>` 并小写；缺失时保留输入 URL。
- 图库：以同一场景页的标题/日期/演员/标签/简介/片商生成 `GalleryDetails`（`id`/`homepage` 用规范 URL，`image` 为空）。
- 演员：`//h1` 名字、`Gender:`/`Birth Place:`（去最后逗号前缀）/`Date of Birth:`（`Jan. 2, 2006` 或 `January 2, 2006`）/`Height:`（`cm`）/`Weight:`（`kg`）/`Hair color:`/`Eyes color:`/`Tattoo:`/`Piercing:`、`actor-view` 首张封面。
- `manifest.domains` 为 2 站点裸域与 `www.`（4 项）；能力为 `media: ["search","url"]`、`gallery: ["url"]`、`performer: ["url"]`，`default_enabled: false`。

已知限制（脚本头部与验证记录同步）：

- `sceneByQueryFragment` 不迁移：上游以片段 `{url}` 构造抓取 URL，而本服务 `media.fragment` 输入不含 URL（URL 走 `media.url`）。
- 演员性别仅在归一化后落入模型允许集合时保留，否则置空。
- 演员标签在本模型无字段，丢弃。
- 规范 URL 解析失败时退回输入 URL。

### 4.17 PetersKingdom WordPress REST 场景页（阶段 3-C 第十三支，已完成）

单一 `scripts/stash_peterskingdom.js` 手写自 `scrapers/PetersKingdom/PetersKingdom.py`，覆盖 `dirtycinema.com`/`milfuckd.com`/`mypovfam.com`/`passionsonly.com`/`pervertedpov.com`/`peterskingdom.com`/`rawwhitemeat.com`/`slutsaroundtown.com` 八个 WordPress 站点。仅导入 `@media/core` 的 `absolute`/`clean`/`http`/`item`/`json`/`xpath`：

- 仅 `sceneByURL`；先抓场景 HTML，用正则 `type="application/json" href="(.+?/wp-json/wp/v2/videos/\d+)"` 取 WordPress 接口地址（相对地址以源站原点解析），再由其主机名定位站点。
- `GET <api_url>?_embed=1` 取影片 JSON：`title.rendered` 标题、`date` 前 10 位日期、`content.rendered`（去标签并解实体）简介、`_embedded['wp:featuredmedia'][0].source_url` 封面、`_embedded['wp:term']` 中 `taxonomy` 为 `video-category`/`video-categories` 的名称作标签。
- `GET https://<host>/wp-json` 取 `name` 作片商。
- 演员从页面 XPath 并集（`Starring` 链接、`jet-listing-dynamic-terms__link` 链接、`single-video__cast-list-item` 链接）取锚文本；锚文本为空时按文档顺序配对该条目的 `data-balloon` 提示文本。
- `manifest.domains` 为 8 站点裸域与 `www.`（16 项）；能力为 `media: ["url"]`，`default_enabled: false`。

已知限制（脚本头部与验证记录同步）：

- 仅移植 `sceneByURL`（上游无搜索）。
- 片商父级（Dirty Cinema/Peter's Kingdom）因本模型 `production_companies` 无 parent 字段丢弃。
- 演员 URL 在本模型 `credits.cast` 无字段，仅保留名字。

### 4.18 NoodleDude Astro island 场景/演员（阶段 3-C 第十四支，已完成）

单一 `scripts/stash_noodledude.js` 手写自 `scrapers/NoodleDude/NoodleDude.py`，覆盖 `noodledude.io`。仅导入 `@media/core` 的 `clean`/`http`/`item`/`xpath`：

- 页面 `//astro-island[@props]` 中 `component-url` 含 `/Player.` 的节点，读取 `props` 属性并递归解码 Astro 的 `[type,value]` 序列（`0` 标量/对象、`1` 数组）后取 `initialVideo`。
- 场景：标题取 `og:title` 末个 `" | "` 之前部分（回退 `video.name`）、日期由毫秒时间戳转 UTC `YYYY-MM-DD`、`length>=10` 作 `runtime`、`description` 经包裹 `<div>` 的 XPath 取块状文本、`songs` 拼为 `Songs:\n<artist> - <name>`、`thumbnail` 封面、`tags[].name` 标签、`performers[]` 演员（名字+头像）。
- 演员：`performer-main-info` 的 `h1` 名字、`performer-links` 链接、`span.fs-s` 别名、`span/span[@title]` 生日（仅保留 `YYYY-MM-DD`）、`performer-description/p` 简介、`performer-image` 头像。
- `manifest.domains` 为 `noodledude.io` 与 `www.`（2 项）；能力为 `media: ["url"]`、`performer: ["url"]`，`default_enabled: false`。

已知限制（脚本头部与验证记录同步）：

- 仅移植 `sceneByURL`/`performerByURL`（上游无搜索）。
- `credits.cast` 仅保留演员名字与头像，别名/生日/社交链接仅在演员资源可用。
- 无 `og:title` 且无 `video.name` 的场景抛错（模型需要标题）。

### 4.19 MilkyCat 商店页表格与封面探测（阶段 3-C 第十五支，已完成）

单一 `scripts/stash_milkycat.js` 手写自 `scrapers/MilkyCat/MilkyCat.py`，覆盖 `milky-cat.com` / `milkycat.com`。仅导入 `@media/core` 的 `absolute`/`clean`/`http`/`item`/`query`/`xpath`：

- 场景：从 `?...` 查询串取影片编号后规范到 `indexe.php?<id>`，标题取 `//p[@class='title_p']`；`product_2` 表中 `count(td)=2` 的行按 `td[1]`/`td[2]` 对齐成 `title No`/`update`/`total time`/`category` 字段，映射番号、`YYYY.M.D` 日期、`N min` 时长（秒）、分类标签。
- 简介：`//p[contains(@class,'main_p')]` 排除 `d_cn`/`d_fr` 与含 `?help`/`?vrfaq`/`afesta.tv` 链接的段落，`<br>` 还原为换行，过滤以 `We re-encode` 等开头的商店通告后按段落拼接。
- 封面：依次尝试 `a.jacket/@href`、`parts/package/<id>f.jpg`、`a.jacket/img/@src`，去重后用受控 `HEAD` 请求取首个可访问地址。
- 搜索：`indexe.php?q=` 的 `//div[@class='MCtitle']/a.title_link`，`title_name` 文本、`href` 绝对化、`img/@src` 封面。片段：从标题/文件名词干提取 `[a-z]{2,4}[-_ ]?\d{2,4}` 编号，搜索需恰好一条命中后复用场景解析。
- `manifest.domains` 为两站裸域与 `www.`（4 项）；能力为 `media: ["search", "url", "fragment"]`，`default_enabled: false`。

已知限制（脚本头部与验证记录同步）：

- 媒体模型 `overview` 会折叠段落换行，块状简介保留为单行文本。
- 片段入口无 URL，`sceneByQueryFragment` 的 `urls` 分支不可达，仅走编号 → 搜索路径。
- 相对 href 的封面候选在受控请求下被跳过（需绝对域内地址），与上游“首个可达封面”意图一致。

### 4.20 Babepedia 演员传记表（阶段 3-C 第十六支，已完成）

单一 `scripts/stash_babepedia.js` 手写自 `scrapers/Babepedia/Babepedia.py`，覆盖 `babepedia.com`，只声明 `performer: ["search", "url"]`。仅导入 `@media/core` 的 `absolute`/`clean`/`http`/`json`/`parse_date`/`query`/`xpath`：

- 演员页：`//h1[@id='babename']` 取名，`//h2[@id='aka'][1]/text()` 按 ` - ` 拆别名，`Born:`/`Died` 行经 `following-sibling::span/a` 与 `(\d+)(?:st|nd|rd|th) of (\w+) (\d{4})` 解析生日（两年份锚点）/卒日，`Nationality` 旗帜 `fi fi-xx` class 取两位国家码，`Ethnicity`/`Eye color`/`Hair color` 经枚举表映射，`Height`/`Weight` 取 `cm`/`kg` 数值，三围在有 `Bra/cup size` 时拼为 `<cup>-<bust>-<waist>`，`Tattoos`/`Piercings`（排除 `None`），`biotext` 简介，`socialicons` 链接（`/onlyfans/` 前缀改写 onlyfans.com）。
- 搜索：`ajax-search.php?term=` 的 JSON 数组，过滤 `type==='search'` 伪行，`value` 空格转下划得 `/babe/<name>` 的 `{id,name,urls}`。
- `manifest.domains` 为 `babepedia.com` 与 `www.`（2 项），`default_enabled: false`。

已知限制（脚本头部与验证记录同步）：

- 上游下载画廊图片并内嵌 data URI 以绕过 Cloudflare；本服务只存单个 `image` 地址，故取主画廊/用户上传首个 href 绝对化，不做内嵌。
- 仅有出生年份（无日/月）时无法表示为 `YYYY-MM-DD`，`birth_date` 置空。
- `fake_tits`（Boobs）与从艺年起止无模型字段，丢弃；`overview`/`tattoos`/`piercings` 按模型上限截断。

### 4.21 Fit18 与 Thicc18 双站点（阶段 3-C 第十七支，已完成）

单一 `scripts/stash_fit18.js` 手写自 `scrapers/Fit18/Fit18.py` 与 `Fit18.yml`，覆盖 `fit18.com`、`thicc18.com` 及 Thicc18 GraphQL 主机 `thicc18.team18media.app`，声明 `media: ["url"]`、`performer: ["url"]`（上游无 slug 搜索）。仅导入 `@media/core` 的 `clean`/`http`/`item`/`query`/`xpath_text`：

- Fit18 影片：`GET /api/<endpoint>?options=<json>` 以 `filters.slug.$eq` 取首条；`data.data` 数组映射标题、`slug` 规范 URL、`release[:10]` 日期、`description` 富文本块拼接为简介、`length` 时长、`poster.signedUrls.jpeg` 按最大 `width` 选封面、`tags` 作类型、`models` 名称作演员。
- Fit18 演员：同一 API 的 `models` 端点以 `filters.slug.$eq` 取首条，映射姓名、`aliases`、`height`/`weight`、`cup-waist-hips` 三围、`portrait` 最大 JPEG；`height` 缺失时回退 `Height:\s*(\d+)` 正则。
- Thicc18 影片：`POST https://thicc18.team18media.app/graphql` 携 `argonath-api-key` 与 `Origin`/`Referer` 头执行 `FindVideo` 查询，映射标题、`description.long||short`（压缩空白并去除 `In 60FPS.` 前缀）、`duration`、`talent.talent.name` 演员。
- Thicc18 演员（上游声明式）：`//div[@class='card info']/h1` 取名，`div[h3='Height'|'Weight'|'Measurements']/h4` 去 `cm`/`kg` 得身高体重与三围。
- `manifest.domains` 为 `fit18.com`/`thicc18.com` 及其 `www.`（4 项）加 `thicc18.team18media.app`，`default_enabled: false`。

已知限制（脚本头部与验证记录同步）：

- 媒体模型的演员仅有姓名，故上游为场景演员附带的模特 URL 丢弃（`performer.url` 操作仍返回模特链接）。
- 媒体 `overview` 将富文本段落换行折叠为空格。
- 演员标签无模型字段，丢弃。

### 4.22 AnimeCharactersDatabase 角色档案（阶段 3-C 第十八支，已完成）

单一 `scripts/stash_animecharactersdatabase.js` 手写自 `scrapers/AnimeCharactersDatabase/AnimeCharactersDatabase.py` 与 `.yml`，覆盖 `animecharactersdatabase.com`，只声明 `performer: ["search", "url"]`。仅导入 `@media/core` 的 `clean`/`http`/`parse_date`/`query`/`xpath`：

- 每次请求带派生的 `Cookie: NOTABOT=<epoch>`（上游用当前时间戳）。
- 演员页：`h3#section001_summary` 后的 `p/a[contains(@href,'character')]` 取名，`div[style*='text-align: left']` 文本为简介（回退 summary 段落），`meta[property='og:image']` 为头像；左表 `th[text()='…']/following-sibling::td/a` 取国籍/生日/出生年/三围/身高，右表 `th[text()='…']/following-sibling::td` 末值取性别/眼色/发色；生日经 `parse_date("D Month YYYY","January 2 2006")`，三围去 `cm` 拼接，身高取数值，性别归一为模型枚举。
- 搜索：`searchall.php?in=characters&sq=` 取 `li/div.tile3top/a` 名称与链接（至多 15 条），再经 `api_series_characters.php?character_q=` 为每条补作品名，未命中的逐条 `character_id=` 回退，名称格式 `<name> (<franchise>)`。
- `manifest.domains` 为 `animecharactersdatabase.com` 与 `www.`（2 项），`default_enabled: false`。

已知限制（脚本头部与验证记录同步）：

- 演员标签无模型字段，全部丢弃；上游可配置的标签前缀/开关未暴露。
- 搜索补作品名会影响缺失结果逐条请求，遵循上游限流警示；展示名可能带同名作品并列。

### 4.23 KB Productions 多站点 Next.js（阶段 3-C 第十九支，已完成）

单一 `scripts/stash_kbproductions.js` 手写自 `scrapers/KBProductions/KBProductions.py` 与 `KBProductions.yml`，覆盖约 107 个网络站点（`ad4x.com`、`mariskax.com`、`nyseedxxx.com` 等），声明 `media: ["url"]`、`performer: ["url"]`。仅导入 `@media/core` 的 `clean`/`http`/`item`，并内嵌上游 `studio_map`（128 项）、`NO_SITE_OF_THEIR_OWN`（18 项）、`tour_domain`（17 项）、`US_states` 两位码（51 项）与 `guess_nationality` 的 `demonyms` 表（346 项）：

- 页面读取：`GET <url>` 后正则提取 `<script id="__NEXT_DATA__" type="application/json">…</script>`，取 `props.pageProps`；支持 `content`（多数站点）与 `video`（NYSeed、MadBros）两种结构，以及 `#<related content id>` 片段在 `content.related_scenes` 中定位同次拍摄的成员片段。
- 场景字段：标题/发布日期（`publish_date`/`createdAt` 截断并把 `/` 换 `-`）、简介（去标签）、时长（`to_seconds` 解析 `1810.24`/`01:17`/`1:02:03`）、封面（`trailer`/`poster_url`/`trailer_screencap`/`extra_thumbnails[0]`/`thumb`/`special_thumbnails[0]` 中首个以 `.jpg/.jpeg/.png` 结尾者，`//` 补 `https://`）、标签、演员（`models_thumbs`/`performers` 名称与头像作 `profile_path`）、片商名（`studio_map` 映射，PurgatoryX 按 `Heaven`/`Hell` 标签改为子系列名）。
- 演员字段：键名统一小写并合并 `fields` 标签/值对，`site_domain` 缺省取页面主机；姓名/头像/简介/生日（跳过 `1969-12-31`）/三围（`|`→`-`）/眼色/种族/发色/身高（cm、英尺英寸、`5'`、`1.75`、纯数字五种）/体重（lbs、kg、无单位按英制站点换算）/国家（`guess_nationality`）/Twitter/Instagram；模型性别归一为枚举，未知值留空。
- 站点处理：`tour_url` 将 `tour_domain` 内站点的裸/`www.` 主机改写为 `tour.` 子域后抓取；`site_url` 对 `NO_SITE_OF_THEIR_OWN` 子品牌使用页面主机作规范站点；`fix_url` 收尾改写 `suckthisdick.com`→`hobybuchanon.com`、`api.nyseedxxx.com`→`nyseedxxx.com`。
- `manifest.domains` 为 107 个站点基域的裸域与 `*.<base>` 通配（214 项，覆盖 `www.`/`tour.`/`members.` 等子域），`default_enabled: false`、`category: "adult"`。

已知限制（脚本头部与验证记录同步）：

- 本项目无 group 资源，`playlist` 生成的 `groups`/trailer 分组丢弃；场景字段不受影响。
- 桥接层返回 UTF-8 文本而非原始字节，`looks_like_image` magic-byte 嗅探不可用；仅按扩展名接受封面，扩展名缺失但上游可嗅探的图片封面被丢弃。
- `follow_legacy_redirect` 仅影响 BareTwinks 退役巡回链接，依赖最终重定向 URL，桥接层不暴露，故不再改写这些旧链接。
- `torso_variant`（对图片 CDN 的 `HEAD` 探测）丢弃，演员头像取上游的回退缩略图 URL，避免向任意 CDN 主机发起请求。
- 场景演员 URL、场景 `code`，以及演员 `tags`/`penis_length`/`circumcised` 在目标模型无字段，全部丢弃。

### 4.24 AnalVids 三站点 HTML 与片段解析（阶段 3-C 第二十支，已完成）

单一 `scripts/stash_analvids.js` 手写自 `scrapers/AnalVids/AnalVids.py` 与 `AnalVids.yml`，覆盖 `analvids.com`/`pissvids.com`/`bustyworld.com` 三个站点，声明 `media: ["url", "fragment"]`、`performer: ["url"]`。仅导入 `@media/core` 的 `absolute`/`clean`/`http`/`item`/`json`/`parse_date`/`replace`/`xpath`/`xpath_text`：

- 场景（`sceneScraper`/`bustyworldSceneScraper`）：`//title` 文本按 `\s*([A-Z]{2,4}\d+\s*)?-\s*((Piss|Anal)Vids|BustyPornWorld)$` 去掉站点后缀作标题；日期取 `//i[contains(@class,"bi-calendar3")]` 按 `2006-01-02` 解析；简介取 `//div[contains(@class,"text-mob-more")]//text()[not(parent::span[contains(@class,"dots")])]` 以空格拼接；演员取 `//h1[contains(@class,"watch__title")]//a`；标签取 `genres-list` 下 `/genre/` 链接；片商取 `/studios/` 链接，`bustyworld.com` 固定为 `DDF Busty`；封面取 `//video/@data-poster` 并补全为绝对 URL。
- 演员（`performerScraper`）：姓名 `//h1`；性别取 `/models/sex/<x>/` 链接并归一为枚举（未知值留空以避免模型校验失败）；国籍取 `nationality` 链接；`urls` 取 `//link[@rel="canonical"]/@href`（缺省回退到输入 URL）；头像取 `model__left` 首个 `img/@src`。
- 片段（`sceneByFragment`）：上游脚本仅做解析器改写，本项目把其行为接入 `media.fragment`——从标题/文件名去扩展名并提取形如 `AB123` 的番号，请求 `https://www.analvids.com/api/autocomplete/search?q=<id>`，要求首条结果 `type == "scene"`，再抓取其 `url` 页面用同一场景规则返回完整媒体记录。
- `manifest.domains` 为三个站点的裸域与 `www.` 主机（6 项），`default_enabled: false`、`category: "adult"`。

已知限制（脚本头部与验证记录同步）：

- 媒体模型无番号字段，上游 `Code`（如 `AA123`）丢弃；片商 `URLs`、场景演员 `URLs` 在目标模型无对应字段，丢弃（演员 URL 操作仍返回演员链接）。
- `media.fragment` 重新从场景页 `<title>` 派生标题，而非直接采用 autocomplete 项名称；两者通常一致。
- 上游 `parseDate` 在无法解析时返回空；本项目 `parse_date` 对非空但不匹配的值会抛错，属项目统一约定。

### 4.25 MilfVR 搜索与场景页（阶段 3-C 第二十一支，已完成）

单一 `scripts/stash_milfvr.js` 手写自 `scrapers/MilfVR/MilfVR.py` 与 `MilfVR.yml`，覆盖 MilfVR 家族 4 站点（`milfvr.com`/`wankzvr.com`/`tranzvr.com`/`brasilvr.com`），声明 `media: ["search", "url"]`：

- 搜索：`GET https://milfvr.com` 取 `csrfst` Cookie（`Set-Cookie`），复制为 `x-csrf-token` 头与 `Cookie: csrfst=<v>`（桥接层无 Cookie jar），随后 `GET https://www.milfvr.com/search/suggest.json?group=yes&q=<keyword>`；仅保留 `icon == "movie"` 的条目，`url` 按 `-` 取末段作场景号并拼 `images.povr.com` 缩略图，结果以裸 `milfvr.com` 主机拼场景 URL。
- 场景页：`detail__header` 的 `h1` 标题、`link[rel=canonical]` 规范 URL、`detail__date` 按 `2 January, 2006` 解析、`detail__txt|more__body` 文本并集拼接简介、`tag-list__body` 标签、`detail__models` 演员、`og:image|photo-strip div[2]` 封面并按 6 条规则改写（`medium.jpg`→`large.jpg`、`472/cover.jpg`→`680/cover.jpg`、各 CDN → `images.povr.com`）；片商按规范主机映射（BrasilVR/MilfVR/TranZVR/WankzVR）。
- `sceneByQueryFragment`（上游对给定 URL 直接抓取）在本服务映射为 `media.url`，因为片段输入不含 URL 字段；`sceneByName` 映射为 `media.search`。
- `manifest.domains` 为 4 站点裸域与 `www.`（8 项），`default_enabled: false`、`category: "adult"`。

已知限制（脚本头部与验证记录同步）：

- 媒体模型无番号字段，上游 `Code`（规范 URL 末段数字）丢弃。
- 搜索依赖从首页复制的 `csrfst` 令牌；若首页不返回该 Cookie，则不带令牌继续请求（与上游一致）。

### 4.26 RealityLovers 引擎 API（阶段 3-C 第二十二支，已完成）

单一 `scripts/stash_realitylovers.js` 手写自 `scrapers/RealityLovers/RealityLovers.py` 与 `RealityLovers.yml`，覆盖 RealityLovers 网络 4 站点（`realitylovers.com`/`playgirlstories.com`/`tsvirtuallovers.com`/`wearecrazy.com`），调用 `https://engine.<domain>/content/` JSON API（静态 `agreedToDisclaimer=true` Cookie 改为请求头），声明 `media: ["search", "url", "fragment"]` 与 `performer: ["url"]`：

- 场景 URL：`videoDetail?contentId=<id>`；标题去尾部 `VR`（`VR Porn`/`VR Porn Video`），片商按域映射（标题含 `play girl stories` 时片商改名并并列 `playgirlstories.com`/`realitylovers.com` 两条 URL），标签为 `categories` 加 `Virtual Reality`（`VOYEUR` 视角再加 `Non-POV`/`Voyeur`），封面取 `mainImages[0].imgSrcSet` 首项并改写文件名，`releaseDate` 与 `starring` 演员、`contentId` 番号（`catalog_number`）一并映射。
- 搜索：对每站点依次 `search?max=100000&page=0&pornstar=0&category=0&perspective=&sort=&s=<keyword>`，`contents[]` 映射标题/URL/`released`（`Oct 15th 2026` 去序数后按 `Jan 2 2006` 解析）/演员/封面（srcset 最宽项）/简介，结果为媒体摘要数组。
- 片段：片段输入无 URL，故跳过上游 `fragment.urls` 分支，仅按标题跨 4 站点搜索，取标题精确匹配（否则首条）后回读 `videoDetail`。
- 演员：`actor?actorId=<id>`；`tsvirtuallovers` 性别 `transgender_female`，其余 `female`，映射出生日期/国家/三围/身高/体重/简介/社交链接/头像（srcset 最宽项）。
- `manifest.domains` 为 4 站点裸域、`www.` 与 `engine.`（12 项），`default_enabled: false`、`category: "adult"`。

已知限制（脚本头部与验证记录同步）：

- 上游 `is_valid_url` 用 HEAD 探测候选封面，CDN 主机不在 `manifest.domains` 内，故不迁移探测：场景封面直接用首个文件名改写，演员头像取 srcset 最宽项。
- `sceneByFragment` 的 `fragment.urls` 分支不迁移（片段输入不含 URL）。
- 演员标签无模型字段，丢弃。

### 4.27 PremiumBukkake 游览页与免费站 JSON-LD（阶段 3-C 第二十三支，已完成）

单一 `scripts/stash_premiumbukkake.js` 手写自 `scrapers/PremiumBukkake/PremiumBukkake.py` 与 `PremiumBukkake.yml`，声明 `media: ["url"]`：

- 从任一输入链接（游览 `premiumbukkake.com/tour2/...`、成员 `members.premiumbukkake.com/scenes/..._vids.html`、免费 `free.premiumbukkake.com/updates/...`）推导 tour/members/free 三条链接；免费页路径去掉 `-(first|second)-camera` 后缀。
- 游览页：`div.section.tour` 的首个区块取 `slide_title` 标题、`slide_text` 简介、`slide_avatar` 图（取目录得 `PB_\d+` 番号并以 `0.jpg` 作封面）、`slide_info_row` 中 `Posted` 日期（`January 2, 2006`）、`Categories:` 标签、`Pornstars:` 演员名。
- 免费站：`application/ld+json`（宽松解析，容忍原始控制字符）补齐简介（按行规整）、`uploadDate` 日期、`thumbnailUrl` 封面、`actor` 演员名与场景类型标签；仅当游览页缺字段时回填。
- 游览页非 200（付费/缺失）时容忍并继续；若合并后仍无标题则抛错。演员页原上游会逐个抓取身高/三围/简介/头像，但媒体 cast 无这些字段，故不抓取。
- `manifest.domains` 为 3 个输入主机与 `www.premiumbukkake.com`（4 项），`default_enabled: false`、`category: "adult"`。番号 `PB_\d+` 映射 `catalog_number`。

已知限制（脚本头部与验证记录同步）：

- 游览页演员的逐人多字段元数据不在媒体模型内，丢弃。
- 免费站 `uploadDate` 可能带时区，仅取日期部分。
- 游览页被付费墙拦截时若免费站也无标题则无法表示。

### 4.28 NastyClub CSV 源与页面回退（阶段 3-C 第二十四支，已完成）

单一 `scripts/stash_nastyclub.js` 手写自 `scrapers/NastyClub/NastyClub.py` 与 `NastyClub.yml`，声明 `media: ["search", "url", "fragment"]`：

- 抓取 `https://<domain>/api/feed` 的 CSV 源（字段 `id/link/title/description/tags/performers/duration/date/image/extra`），以最小 RFC-4180 解析（支持引号内逗号/换行/双引号转义）。
- 所有域都渲染全部场景，故按各频道 feed 中是否含 `row.id` 判断场景所属频道（`bangvan.com`/`cuckold.xxx`/`homemade.xxx`/`mature.club`/`pickup.club`；优先输入链接自身主机），规范 URL 落在该频道域。
- `sceneByURL` → `media.url`：`nastyclub.com` 枢纽 feed 按 `/video/<slug>` 查行映射（标题/简介/标签/演员/时长秒/日期前 10 位/封面/片商）；feed 无命中时回退抓取场景页（`tab-title` 标题、`up_description` 逐行规整简介、`video#video-player @poster` 封面、`up_starring a` 演员，无日期/标签/时长）。
- `sceneByName` → `media.search`：按标题相似度升序后反向取子串命中或相似度 > 0.5 的场景，至多 10 条。
- `sceneByQueryFragment`/`sceneByFragment` → `media.fragment`：仅按标题，取相似度最高且 ≥ 0.9 的场景。
- `difflib.SequenceMatcher.ratio()` 以 Ratcliff/Obershelp 匹配块比率（`2*M/T`）重实现。
- `manifest.domains` 为枢纽、`nasty.club` 与 5 个频道及其 `www.` 变体，`default_enabled: false`、`category: "adult"`。

已知限制（脚本头部与验证记录同步）：

- 上游 `cache_to_disk(ttl=600)` 依赖文件系统，沙箱无此能力；每个操作在单次调用内记忆化各 feed，跨操作不再缓存。
- 片段输入不带 URL，上游 `sceneFromFragment` 的 `fragment.urls` 分支不迁移。
- 沙箱内写死的相似度算法与 Python `autojunk` 启发式在标题长度远小于 200 时等价。

### 4.29 MarsMedia 共享 NATS 游览 JSON API（阶段 3-C 第二十五支，已完成）

单一 `scripts/stash_marsmedia.js` 手写自 `scrapers/MarsMedia/MarsMedia.py` 与 `MarsMedia.yml`，声明 `media: ["search", "url", "fragment"]`、`gallery: ["url"]`、`performer: ["search", "url"]`：

- 共享 `https://nats.mygaycash.com/tour_api.php/content/*` JSON API，按 `x-nats-cms-area-id` 区分 11 个站点（`barebackcumpigs`/`barebackthathole`/`bearfilms`/`breedmeraw`/`bringmeaboy`/`bulldogpit`/`hairyandraw`/`hardbritlads`/`southernstrokes`/`touchthatboy`/`twinksinshorts`），并带 `x-nats-entity-decode: 1` 与固定 `x-nats-natscode`。
- 内容发现：`content/page` 取 `/videos`、`/models` 区块（`cms_block_id`），`/scene/:slug` 页存在则场景路由用 `scene` 否则 `video`；`content/config` 取 CDN 服务器；`content/sets`（`cms_set_ids`/`content_type`/`slug`/`text_search`）与 `content/data-values`（`name`/`slug`）检索。
- 场景：按 `cms_set_id` 映射标题/简介/`added_nice`（前 10 位）/最宽缩略图（`cdn` + `fileuri` + `?signature`）/分类+标签/`Models` 演员/`code`；片商取 `Studio` 值或站点默认名，属 `NETWORK_STUDIOS` 时追加 `Mars Media` 父级公司；规范 URL 为 `https://tour.<domain>.com/<scene|video>/<slug>`。
- URL 解析：`VidID=` / `/(video|scene)/<id|slug>` / 旧式 `/(tour/)?(updates|trailers)/<title>.html`（去站点前缀后按标题搜索）；图库 `/photo/<id|slug>`；演员 `/model/<slug>`。跨站点 `best_match` 优先同域结果。
- `sceneByURL`/`sceneByName`/`sceneByQueryFragment` → `media.url`/`media.search`/`media.fragment`；`galleryByURL` → `gallery.url`；`performerByURL`/`performerByName` → `performer.url`/`performer.search`。片段输入无 URL，跳过上游 `fragment.urls` 分支；因输入不含日期，标题精确匹配（上游另需日期一致）后返回。
- 图库：`id`=`cms_set_id`，封面/日期/片商/标签/演员齐全；演员档案映射姓名/规范 URL/`data_detail_values.preview["11"]` 头像。
- `manifest.domains` 为 NATS 主机与 11 站点的裸域、`www.`、`tour.` 变体，`default_enabled: false`、`category: "adult"`。

已知限制（脚本头部与验证记录同步）：

- 上游 `cache_to_disk` 装饰器依赖文件系统，沙箱无此能力；每个操作在单次调用内记忆化 `page`/`block`/`scene_path`/`config`/`sets`/`models`，跨请求不再缓存。
- `sceneByFragment`/`performerByFragment` 的 `fragment.urls` 分支不迁移（片段输入不含 URL）；故场景片段仅按标题匹配、演员片段不提供（片段输入不含 `name`）。
- 上游 `ScrapedGallery` 无封面字段（仅记日志）；本服务图库模型有 `image`，故保留封面。
- groupByURL 因本项目无 group 资源搁置。

### 4.30 BellesaPlus REST 视频 API（阶段 3-C 第二十六支，已完成）

单一 `scripts/stash_bellesaplus.js` 手写自 `scrapers/BellesaPlus/BellesaPlus.py` 与 `BellesaPlus.yml`，声明 `media: ["url"]`：

- 解析 `/videos?/<数字>` 视频 ID，请求 `https://www.bellesa.co/api/rest/v1/videos/<id>`，响应取 `value` 或根对象。
- 仅接受 `access.plus == 1` 且 `access.bellesa != 1`、且 `content_provider[0].handle` 属 6 个 Bellesa 原创系列的场景；免费 bellesa.co 与转载片商直接报错。
- 场景映射：标题、`code`=`catalog_number`、`posted_on`（unix 秒→UTC `YYYY-MM-DD`）、`description`→简介、`image`→海报、`duration`→时长、`performers`→演员；片商为 `content_provider.name`，父级 `Bellesa` 作为第二家 `production_companies` 输出。
- 标签：32 条 `TAG_REPLACEMENTS`（映射后连字符转空格）与 14 条 `BAD_TAGS` 过滤，并剔除片商名与演员名。
- 高级视频返回 HTTP 402 Payment Required 但正文含元数据；`allow_not_found` 现额外放行 402，故正文仍可读取（本支对 `src/runner.rs` 的唯一改动）。
- `manifest.domains` 为 `bellesa.co`/`bellesaplus.co` 及 `www.` 变体，`default_enabled: false`、`category: "adult"`。

已知限制（脚本头部与验证记录同步）：

- 本服务媒体模型无 `urls` 列表，场景 URL 作为 `homepage`，数字 ID 作为 `catalog_number`。
- 片商父级 `Bellesa` 无模型字段，以第二家 `production_companies` 表示。
- 上游仅 `sceneByURL`，故仅声明 `media: ["url"]`。

### 4.31 CathysCraving 会员站点场景页（阶段 3-C 第二十七支，已完成）

单一 `scripts/stash_cathyscraving.js` 手写自 `scrapers/CathysCraving/CathysCraving.py` 与 `CathysCraving.yml`，声明 `media: ["url"]`：

- 场景页为会员专属，站点 Cookie 由共享 `cookie_config_schema` 配置字段提供，`http()` 自动注入 `Cookie` 头；缺配置直接报错。
- 标题位于 `/iframe-<n>.html` 子页：取首个含 `scene` 类与首个含 `title` 类的 `span`，以「: 」拼接。
- 发布日期仅在场景索引表：`SCENE INDEX` 链接→索引页→定位 `View Scene` 且 `href` 为当前 URL 的 `table` 行→`Added -` 后的 `<b>` 按 `01-02-2006` 解析；索引页取回失败仅省略日期；仅 `When -` 月度日期不可表示，故丢弃。
- 演员：`/girls+guys/` 链接（排除 `girls.html`），页名经 28 条 `PERFORMER_NAMES` 映射得到全名；标签取 `keywords` 区指向 `categories` 的链接。
- 番号从标题前缀 `Scene <n>:` 提取；简介取 `description` 的 `span`；片商固定为 `Cathy's Craving`。
- `manifest.domains` 为 `cathyscraving.com` 及 `www.`/`members.` 变体，`default_enabled: false`、`category: "adult"`。

已知限制（脚本头部与验证记录同步）：

- 本服务无二进制图像管线，上游 data-URI 封面（本身需会员 Cookie）不嵌入、不输出。
- 上游 `When -` 仅到年月，媒体日期模型要求 `YYYY-MM-DD`，故丢弃，仅使用完整 `Added -` 日期。
- 上游 `sceneByQueryFragment` 依赖 `fragment.urls`，本服务片段输入不含该字段，故仅提供 `media.url`。

### 4.32 ExploitedTeens 会员站点场景页（阶段 3-C 第二十八支，已完成）

单一 `scripts/stash_exploitedteens.js` 手写自 `scrapers/ExploitedTeens/ExploitedTeens.py` 与 `ExploitedTeens.yml`，声明 `media: ["url"]`：

- 场景页为会员专属，整段 `Cookie` 头由共享 `cookie_config_schema` 配置字段提供并经 `http()` 注入；与上游一致要求同时含 `setup1_PSLOGIN` 与 `eteens`，缺失即报错。
- 规范 URL 取 `link[rel=canonical]`，无则用输入；标题取 `video-details` 首个 `<h1>`，缺失即报错。
- 发布日期仅见会员搜索结果：以标题查 `https://members.exploitedteens.com/?s=`，在 `article.type-video` 中匹配首个链接为当前场景的条目，读 `.date` 按 `January 2, 2006` 解析；失败仅省略日期。
- 简介取 `post-entry` 全部文本；演员按 `&` 拆分并去 `Returns`；标签含 `talent-value` 的 `Age`（18–99 去重为「N Year Old Woman」）与 `a[rel=tag]` 经 `TAG_MAP` 重命名，并追加 `Members Only`。
- 封面取 `video-js` 的 `poster`；番号取首个 `source` 文件名主干；片商固定 `Exploited Teens`。
- `manifest.domains` 为 `exploitedteens.com` 及 `www.`/`members.` 变体，`default_enabled: false`、`category: "adult"`。

已知限制（脚本头部与验证记录同步）：

- 上游下载 poster 并以 base64 data URI 内嵌以绕过会员校验；本服务只能返回 URL，故 `poster_path` 保留原始 poster URL（本身仍需会员 Cookie 才能加载）。
- 上游 `sceneByQueryFragment` 读取 `args["url"]`；本片段输入不含 URL，故仅提供 `media.url`。
- 共享 Cookie 配置按 `name=value; ...` 整段提供，不再支持上游「仅填 cookie 值」的简写。

### 4.33 GloryHoleSwallowMembers 会员站点场景页（阶段 3-C 第二十九支，已完成）

单一 `scripts/stash_gloryholeswallowmembers.js` 手写自 `scrapers/GloryHoleSwallowMembers/GloryHoleSwallowMembers.py` 与 `GloryHoleSwallowMembers.yml`，声明 `media: ["url"]`：

- 场景页为会员专属，整段 `Cookie` 头由共享 `cookie_config_schema` 配置字段提供并经 `http()` 注入，并追加 `; warn=true`；缺配置直接报错。
- 标题取 `meta[property=og:title]`，回退 `div.objectInfo` 的 `<h1>`；含 `VIP\d?` 时追加 `Bonus Scenes`。
- 日期取 `Released` 的 `<span>`；最早非回复评论日期比名义发布日早 4 天以上，或缺失发布日，则改用评论日期并追加 `Estimated Date`。
- 简介取 `objectInfo/content` 下各 `<p>` 以空行拼接；标签取 `Tags` 段落链接并附加派生标签。
- 封面来自内联脚本的 `useimage`，`/members/` 映射为 `/tour/`（gloryholeswallow/cumclinic）或 `/`（其它），再以 `<base>` 解析；番号取下载链接文件名公共前缀（去 `.mp4` 与尾随 `_`）。
- 片商按域映射（`cumpsters`/`gloryholeswallow`/`spytug`/`cumclinic`）。
- `manifest.domains` 为两站点的裸域、`www.`、`members.` 变体，`default_enabled: false`、`category: "adult"`。

已知限制（脚本头部与验证记录同步）：

- 上游无 Cookie 时以「不可重定向的 HEAD」探测假定公开 URL，只返回该 URL 或 `Members Only` 标签；沙箱会跟随同源重定向，无法忠实复现该探测，故要求会员 Cookie 并始终返回完整场景元数据。
- 因此不再输出 `Members Only` 与额外公开 URL 字段。

### 4.34 Tokyohot 场景页（阶段 3-C 第三十支，已完成）

单一 `scripts/stash_tokyohot.js` 手写自 `scrapers/Tokyohot/Tokyohot.yml`（声明式 `sceneByURL`）与 `scrapers/Tokyohot/Tokyohot.py`（`sceneByFragment`），声明 `media: ["url", "fragment"]`：

- `media.url` 按主机分派：
  - 公开 `tokyo-hot.com`/`www`：声明式 XPath。标题 `//div[@class="pagetitle"]/h2/text()`；简介 `//div[@class="sentence"]//text()`（`clean()` 解码实体）；日期 `$movieinfo/dd[$tagexists+5]/text()`（`$movieinfo`=`//div[@class="infowrapper"]/dl[@class="info"]`，`$tagexists`=`count(.../dt[text()="Tags"])`），按 `2006/01/02` 解析；演员 `$movieinfo/dd[1]/a/text()`；封面 `//li[@class="package"]/a[1]/@href` 经 `absolute`。`id` 取 URL `/product/<id>` 段。
  - `my.` 会员页：Python `ScenePage` 结构。标题 `div.pagetitle`；片商取 `infowrapper` 内首个含 `vendor` 的 `<a>` 文本；标签取含 `type=play` 的链接；演员取含 `cast` 的链接，逐个抓取演员页取 `div.pagetitle.mb0` 姓名与 `div#profile img/@src` 头像作为 `profile_path`；简介 `div.sentence` 全文；日期遍历 `infowrapper//dd` 以 `(\d{4})/(\d{2})/(\d{2})` 提取；封面 `//video/@poster`。
- `media.fragment`：标题转为小写并将空白替换为 `_`，按 4 条正则（多段 N `(n\d{4})\D*_\D{2}(\d)\S*`、单段 N/K/KB）提取番号（多段附分段号），GET `my.tokyo-hot.com/product/?q=<code>`，取首个 `<a class="rm">` 的 `href` 拼为场景 URL 再解析；标题为 `番号[ - Part N][ - 页面标题]`。无番号或无结果均报错。
- 片商→`production_companies` 单条；标签→`genres`；演员→`credits.cast`（仅姓名与 `profile_path`）。
- `manifest.domains` = `tokyo-hot.com`/`www.tokyo-hot.com`/`my.tokyo-hot.com`，`default_enabled: false`、`category: "adult"`。

已知限制（脚本头部与验证记录同步）：

- 封面与演员头像不作 base64 内嵌（fetch 桥返回文本而非二进制），改为保留原始图片 URL。
- 演员身高/体重/三围上游会解析进演员 JSON，但场景 `cast` 无对应字段，故丢弃。
- 上游 `requests.get(verify=False)` 的不校验证书语义在桥层面无意义（始终校验证书）。

### 4.35 PornoLab 论坛帖场景页（阶段 3-C 第三十一支，已完成）

单一 `scripts/stash_pornolab.js` 手写自 `scrapers/PornoLab/pornolab.yml`（`sceneByURL`）与 `scrapers/PornoLab/pornolab.py`（bs4 `Parser`），声明 `media: ["url"]`：

- 仅 `pornolab.net`/`www` 论坛帖；页面须含 `div.post-user-message`（否则报错），其内 HTML 在解析前先按 `div.sp-wrap`（剧透）与 `span.post-hr`（分隔线）的 `element.html()` 子串原地移除，等价于 bs4 的 `decompose()`。
- 字段一律以 `<span class="post-b">标签[:]</span>` 为锚点，取 `following-sibling::node()` 后在 JS 中复刻 bs4 `get_field_text`：以紧邻节点文本为种子，再追加后续 **元素** 兄弟（遇 `post-b`/`post-br` 的 `<span>` 停止），`trim` 后去前导 `:`；标签无冒号时回退到第 2/第 3 个兄弟节点文本。标题标签 `Название ролика`、片商 `Студия`、番号 `Студийный код фильма`、导演 `Режиссер`、标签 `Жанр`、演员 `В ролях`（缺失时退回 `Имя актрисы`）。
- 标题：优先标题字段（去 `[...]`、`(...)`、`/...` 后缀）；其次 `div.post-align > span` 首行；再次帖内首个 `<span>`；最后 `h1.maintitle`。均缺失则报错。
- 简介：以 `starts-with(., "Описание")` 的 `post-b` 标签为界，收集其 `following-sibling::node()` 的文本（遇下一个 `post-b`/`post-br` 停止），去前导 `:`。
- 演员：以 `[,&](?=[^()]*(?:\(|$))` 切分（括号内逗号/`&` 不切），再全局删除 `(...)` 别名后取姓名→`credits.cast`；标签 `Жанр` 逗号切分→`genres`；片商→`production_companies` 单条；导演→`credits.crew`（`job: Director`）；封面 `var.postImg@title` 经 `absolute`；番号→`catalog_number`（缺省时 `id` 取源 URL）。
- `manifest.domains` = `pornolab.net`/`www.pornolab.net`，`default_enabled: false`、`category: "adult"`。

已知限制（脚本头部与验证记录同步）：

- `sceneByFragment` 需 `args["urls"]`（在论坛帖 URL 中匹配域名再抓取），本服务的片段输入不含 URL，故不迁移（在其输入下上游亦必然失败）。
- `groupByURL` 为 group 资源，本服务不建模。
- `Подсайт и сайт`（`get_urls`）与演员别名/性别、`get_date`/`get_duration` 在场景模型上无对应字段（上游 `parse_scene` 亦未输出日期），全部丢弃。
- bs4 兄弟游走以单次 XPath `following-sibling::node()` + JS 拼接近似；元素紧随标签而后无文本节点时的「元素文本重复累加」行为与上游一致（瑕疵同源），但嵌套边界标签在行内元素内的识别未单独复现。

### 4.36 IFeelMyself 场景/演员（阶段 3-C 第三十二支，已完成）

单一 `scripts/stash_ifeelmyself.js` 手写自 `scrapers/IFeelMyself/IFeelMyself.yml`（声明式 `sceneByURL`/`sceneByName`/`sceneByQueryFragment`/`performerByName`）与 `scrapers/IFeelMyself/IFeelMyself.py`（`sceneByFragment` 文件名检索），声明 `media: ["search", "url", "fragment"]` 与 `performer: ["search"]`：

- 站点 `ifeelmyself.com`/`www`；页面场景为 `table.ppss-scene`（缺失则报错）。`media.url` 命中封面 URL（`/(\d+)/([fFmM]\d+)-\d+[a-z]*\.jpg`）时改写为 `public/main.php?page=flash_player&out=bkg&media_id=<media_id>&artist_id=<artist>` 播放页再抓取。
- 场景字段：标题 `entryHeading a[1]`、演员 `entryHeading a[2]`（`_`→空格）、日期 `blog-title-right`/`entryDatestamp`（`02 Jan 2006`）、简介 `td.blog_wide_new_text`/`entryBlurb`（`clean`）、标签 `span.tags-list-item-tag`；媒体/艺人 id 由封面路径 `/(\d+)/([fm]\d+)-\d+/` 解析（回退 `div#player__<media>-<artist>`），据此合成 `flash_player` 播放页作为 `id`；片商固定 `I Feel Myself`。标题/简介复刻上游 `utf8AsCp1252`：按 Windows-1252 高位表把字符还原为字节后 `decodeURIComponent` 重解 UTF-8。
- `media.search`：`quick_search&view_by=news&keyword=` 结果按 `data-scene-id` 去重，跳过含 `img.blog-photo-preview` 的相册行，返回摘要（id 取播放页或封面）。
- `media.fragment`：从 `filename`/`title` 匹配文件号 `[fm]\d{3,5}-\d+`，按艺人 id 作为关键词分页检索（`offset` 每次 +10，上限 300），比对封面尾部 `/<artist>-<index>[a-z]*\.jpg` 定位场景；无文件号或无匹配则报错。
- `performer.search`：取 `entryHeading a[2]` 姓名去重，`artist_id=f/m` 前缀判性别（female/male），头像 `bcdn.ifeelmyself.com/artists/<id>.jpg`。
- `manifest.domains` = `ifeelmyself.com`/`www.ifeelmyself.com`，`default_enabled: false`、`category: "adult"`。

已知限制（脚本头部与验证记录同步）：

- 上游 `sceneByFragment` 读取 `fragment["urls"]`/`fragment["files"]`，本服务片段输入仅含 `title`/`catalog_number`/`filename`/`fingerprint`，故仅按标题/文件名检索（已记录）。
- `sceneByQueryFragment` 在片段负载中看不到 URL，故仅文件号路径接入 `media.fragment`，封面 URL 改写仅在 `media.url` 内生效。
- 场景/演员 `urls` 列表收敛为单一 `homepage`/演员简介 `id`；cast 条目上的场景简介 URL 无模型字段，丢弃。
- `groupByURL` 为 group 资源，本服务不建模。

### 4.37 FantiaJp 帖子（阶段 3-C 第三十三支，已完成）

单一 `scripts/stash_fantiajp.js` 手写自 `scrapers/FantiaJp/FantiaJp.yml`（`sceneByURL`/`galleryByURL`）与 `scrapers/FantiaJp/FantiaJp.py`，声明 `media: ["url"]` 与 `gallery: ["url"]`：

- `requests.Session` 的 Cookie 保存以读取首页 `set-cookie` 头并在 API 调用中经 `Cookie` 头重放复刻；同时从首页 `meta[name='csrf-token']` 取 `X-CSRF-Token`，附 `X-Requested-With: XMLHttpRequest`，UA 固定为上游 Chrome 串。
- 输入须命中 `/posts/<id>`（缺失则报错）；`GET api/v1/posts/<id>` 取 `post`（缺失则报错）。
- 场景：标题 `title`、简介 `comment`、封面 `thumb_micro` 去 `micro_`、日期 `posted_at`（RFC 1123，固定字段正则取日历日期）、标签 `tags`、演员 `fanclub.creator_name`（头像 `fanclub.user.image.large`，`/images/fallback/` 默认图丢弃）；片商 `fanclub.name`，父级 `Fantia` 因模型无字段丢弃。
- 图库复用同一次帖子请求，映射标题/简介/封面/日期/片商（纯字符串）/标签与演员链接。
- `manifest.domains` = `fantia.jp`/`www.fantia.jp`，`default_enabled: false`、`category: "adult"`。

已知限制（脚本头部与验证记录同步）：

- 片商父级 `Fantia` 无对应模型字段，丢弃。
- 演员 `images` 列表收敛为单张头像；`/images/fallback/` 默认图剔除。
- `posted_at` 以固定字段正则解析，不做时区换算，保留源时间戳的日历日期。
- 上游未声明搜索/片段入口，故仅实现 `media.url` 与 `gallery.url`。

### 4.38 AEBN 电影/章节与演员（阶段 3-C 第三十四支，已完成）

单一 `scripts/stash_aebn.js` 手写自 `scrapers/AEBN/AEBN.yml`（声明式 `performerByURL` 与 `groupByURL`）与 `scrapers/AEBN/AEBN.py`（`sceneByURL`），声明 `media: ["url"]` 与 `performer: ["url"]`：

- 上游 `requests.Session` 的静态 `ageGated=true` Cookie 改为显式 `Cookie` 请求头（同源重定向仍不跨域）。
- `movie_page_url` 归一化：`aebn.com` 且路径含 `/movies/` 时去片段；ManSurfer 式 `?movieId=&genreId=` 依据 `genreId`（101→straight、102→gay，缺省 straight）分发到 `https://<genre>.aebn.com/<genre>/movies/<id>`；否则报错。
- 场景页（电影）：标题 `dts-section-page-heading-title`、简介 `dts-section-page-detail-description-body`、时长（`Running Time` 的 `HH:MM:SS`→秒）、类别标签、`dts-modal-boxcover-front` 封面绝对化、演员（`dts-movie-star-wrapper` 名称）、导演（→`credits.crew`，job `Director`）、片商（`section-detail-list-item-studio`，去尾逗号）。
- 片段章节：`#scene-N` 按 `id`、`#rl_N` 按 `section[starts-with(@id,"scene-")]` 序号（1 起）匹配；标题取章节封面 `alt`，缺失时「电影名, 章节名」；时长取 `dts-scene-title-metadata`；标签为章节 `scene-strip-meta-data` 链接加电影类别；封面取章节 `img@src` 去查询串（全分辨率）；`homepage` 为 `canonical#<section id>`。
- 演员：姓名、性别（`TS`→`transgender_female`，其余按模型枚举清洗）、`link[rel=canonical]` 与 Twitter 链接、生日（`Jan 2, 2006`）、身高/体重（取括号内 cm/kg）、种族（`White`→`Caucasian`）、眼色/发色、简介、头像（`//`→`https://` 去查询串）。
- `manifest.domains` = `aebn.com`/`www.aebn.com`/`gay.aebn.com`/`straight.aebn.com`/`mansurfer.tv`/`www.mansurfer.tv`，`default_enabled: false`、`category: "adult"`。

已知限制（脚本头部与验证记录同步）：

- `groupByURL`（group 资源）不迁移。
- `production_date` 子请求（`m.aebn.net/movie/2257/<id>`）无对应模型字段，不执行；场景 `date` 取发行日期。
- Cast 条目上游携带演员 URL，但 Cast 模型无 URL 字段，仅保留姓名；片段 `groups` 同理丢弃。
- 非标准演员性别/种族值按模型枚举清洗或丢弃。

### 4.39 CDP 浏览器宿主与 17 条 useCDP 规则（阶段 4，部分完成）

`src/browser.rs` 实现真实 CDP 浏览器宿主，供无法用受控 HTTP 取到可用 HTML 的脚本调用：

- 后端：直连 `CDP_URL`（可选 `CDP_TOKEN`，`ws`/`wss`）优先；否则复用 `SANDBROWSER_URL`+`SANDBROWSER_SANDBOX`，先 `POST /sandbox/{id}/cdp/apply` 取得一次性 CDP 票据再连接。均未配置时调用报错，不回退 `http()`。
- 每次脚本执行新建独立浏览器上下文（`Target.createBrowserContext`→`createTarget`→`attachToTarget`），结束显式 `closeTarget`+`disposeBrowserContext`，并发来源不共享 Cookie/localStorage。
- `@media/core` 暴露 `browser_http`/`browser_json`/`browser_open`/`browser_eval`/`browser_cookies`/`browser_set_cookies`/`browser_screenshot` 与原始 `cdp()`；高层与原始合计每次执行 ≤64 次，单条 CDP 消息 ≤16 MiB，页面 ≤8 MiB、截图 ≤4 MiB。
- 顶层导航与 `Page.navigate`/`Target.createTarget` 的 URL 必须命中 `manifest.domains`（含 `*.` 通配）且为 HTTPS，`Browser.close` 等破坏性方法被拒绝。信任边界：浏览器 DNS 由 Chrome 解析，白名单只防笔误，不作为 SSRF 沙箱。
- 管理接口：`GET /admin/browser`（+ `/api/v1`）返回 `{backend, version, target_count}`，未配置时 503；`POST /admin/browser/restart`（+ `/api/v1`）让 sandbrowser 调 `/sandbox/{id}/browser/restart`，直连模式返回 400。

迁移的 17 条 `driver.useCDP: true` 规则：

- 声明式（12 条，`tools/stash_convert.rb` 检测 `useCDP` 后把主 fetch/subScraper 改为 `browser_http` 并生成 `BROWSER_WAIT_MS`/`BROWSER_HEADERS`）：AussieFelatioQueens、Caribbeancom、DirtyFlix、Frolicme、HouseOfGord、IrmaosDotados、LordAardvark、Milovana、MyCherryCrush、NVGNetwork、RealityStudio、Strokies。
- 手写（5 条）：`stash_dmm_doujin.js`（图库 URL，`wait_ms:5000` 与 `発売日` 多格式）、`stash_fakku.js`（图库 URL）、`stash_xslist.js`（演员搜索/URL）、`stash_iwantclips_cdp.js`（`iwc-new-design=on` Cookie，媒体搜索/片段与演员搜索；片段只有标题/文件名，以标题搜索取首条，记录语义损失）、`stash_ladyboygold.js`（9 方法，主体走 `nats.islanddollars.com/tour_api.php/content/*` JSON，`show_video.php`/演员页走浏览器 XPath）。
- 夹具：`src/runner/tests/stash_browser_cdp.rs`（12 条声明式）、`stash_dmm_doujin.rs`、`stash_fakku.rs`、`stash_xslist.rs`、`stash_iwantclips_cdp.rs`、`stash_ladyboygold.rs`；桥接与限额测试在 `src/runner/tests/browser_cdp.rs`。

已知限制：其余 30 条 `useSurf` 规则仍未迁移（Surf 的 HTTP 行为不能直接视为普通 GET）；`DMM` 的 5 秒等待受 `SCRIPT_TIMEOUT_MS` 约束，长等待时应调高该值；本地只对 mock 与 sandbrowser 冒烟，CI 不运行真实浏览器；LadyboyGold 的复数图片、片商父级、CareerLength 等因模型无字段丢弃（脚本头部记录）。

## 5. 验证与完成标准

### 5.1 逐操作记录进度

在清单关联的迁移记录中，按“上游规则路径 + 资源类型 + 操作”维护状态，而不是仅按 JS 文件存在与否统计：

| 状态 | 含义 |
| --- | --- |
| 待迁移 | 尚无对应 JS 实现 |
| 已实现 | 已有实际处理逻辑，尚未完成等价性验证 |
| 离线验证通过 | 使用固定输入验证解析、请求与字段语义 |
| 线上验证通过 | 在记录的日期、网络及配置条件下调用成功 |
| 阻塞 | 记录缺少的能力、配置、上游服务或网络条件，并保留最后验证结果 |

离线验证与线上状态分别保留：已经通过夹具的脚本遇到 DNS 阻塞时，不能抹去离线证据，也不能继续标为线上可用。目前 inventory 中的 implementation 只指向已适配文件，尚未包含上述完整进度字段。

### 5.2 每批验收

按共享实现和依赖划分小批次，每批交付可加载的 JS、必要宿主能力、配置声明、夹具、覆盖记录和来源许可。新增操作至少验证：

- 模块加载、配置默认值与校验、脚本升级和移除。
- 有结果、明确无结果、分页、去重及不透明 ID 原样取得详情。
- 字段映射、时长单位、日期、演员/导演/片商关系，缺失值保持未知。
- 页面结构变化、身份不匹配、鉴权失败、404、验证页、网络错误和超时。
- URL 与域名约束、输出类型校验、错误信息不包含配置凭据。
- 批量来源下的并发上限、请求预算、部分失败，以及前端来源筛选与类型选择。

对可运行的上游实现，使用同一固定输入做行为对照；其他实现保留来源规则与期望结果的对应证据。已有的合成夹具不能单独证明真实站点可访问，线上测试记录也不能替代对解析边界的回归测试。

### 5.3 全量完成条件

- 703 份规则全部有明确归属；702 份入口规则的目标操作均有实际实现，公共规则有依赖测试覆盖。
- 合并或别名规则有双向映射，不能用删除清单项减少分母。
- 上游实际支持的搜索、URL 与片段操作均有对应入口和测试；未支持的操作有明确能力说明。
- 所有资源类型通过各自数据模型校验，来源身份稳定，没有借影视类型隐藏演员/图库数据。
- Python、PowerShell、CDP、Surf 等差异均已实际处理；仍有阻塞项时，不宣称全部完成。
- 每项已交付操作通过离线验收；线上可用性按来源单独记录，注明配置条件和未验证部分。
- 没有固定空数组、固定 unsupported 异常或只转发至 Stash 的占位脚本被计入原生迁移成果。

## 6. 发布、回退与上游更新

保留现有来源、来源权重、成人内容默认范围和接口兼容性。安装与启用要分开：批量导入的新来源按验收结果分批启用，不能仅因文件出现在 scripts 目录就让一次聚合搜索调用数百个来源。相关行为须先在阶段 1 实现并测试。

每批使用独立英文提交，提交说明包含变更目的、覆盖规则、实际验证及限制。升级失败保留旧脚本；需要运行器变更的批次，先验证兼容性再发布来源。上游更新按固定提交和哈希比较差异，经重新验证后更新，不直接以新 YAML 覆盖已验证行为。

改编来源保留许可证、作者信息、参考提交与修改记录，并更新 [第三方声明](../THIRD_PARTY_NOTICES.md) 和 [AGPL-3.0 许可](community-scrapers-AGPL-3.0.txt)。

## 7. 下一批具体任务

1. 完成逐操作能力与依赖审计，补齐同一规则中影视、演员和图库操作的差异。
2. 定稿能力声明、多资源模型与 URL/片段入口，列出兼容旧调用方的测试。
3. 实现来源启用范围和请求预算，再开始批量安装。
4. 选取已有 JavDB 作为对照，补充具有代表性的 XPath、JSON、URL-only 规则，验证转换工具与后处理语义。
5. 转换第一批规则并记录逐项覆盖，再推进共享 Python/API 家族和特殊驱动。

不按规则文件数量直接承诺工期；首批验收后，依据已确认的语义、共享依赖和线上阻塞情况制定后续批次。当前 JavDB 的非公网 DNS 解析问题继续单独记录，不通过放宽运行器出站限制来掩盖。

## 8. 基线检查命令

以下命令在仓库根目录运行，适用于当前已有实现；它们不会证明未迁移规则已完成。

```sh
cargo test --locked
cargo fmt --check
cargo clippy --locked --all-targets -- -D warnings
npm run test:frontend
```

核对清单与统计口径：

```sh
python3 - <<'PY'
import json
from pathlib import Path

data = json.loads(Path("docs/stash-community-inventory.json").read_text())
entries = data["entries"]
summary = data["summary"]
assert len(entries) == summary["definitions"]
assert len({entry["path"] for entry in entries}) == len(entries)
assert sum(entry["film_metadata"] for entry in entries) == summary["film_definitions"]
assert sum(bool(entry["methods"]) for entry in entries) == summary["entrypoint_definitions"]
assert sum(bool(entry["implementation"]) for entry in entries) == summary["ported_rule_files"]
print(json.dumps(summary, ensure_ascii=False, indent=2))
PY
```
