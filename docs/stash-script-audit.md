# Stash 命令式脚本迁移审计

本文件记录 CommunityScrapers 中仍使用 `script` 动作的规则到解释器入口、共享模块和宿主能力的依赖关系，
用于阶段 3（命令式规则迁移）的分批依据。基线为固定提交 `1564334cf827c97e9d5c0a247823b6eedac444ca`，
与 [stash-community-inventory.json](stash-community-inventory.json) 一致；覆盖尚未适配的 **158** 份 script 规则。

## 按共享库归并

| 共享模块 | 规则数 | 说明 |
| --- | ---: | --- |
| 独立脚本 | 83 | 未引用 AyloAPI/Altwolia 等共享 scraping 库的单文件/小簇站点脚本（个别仍用 cloudscraper/curl_cffi，归入批次 D） |
| AyloAPI | 35 | 同一 REST/GraphQL 客户端；需从站点首页取 `instance_token`，查询 `site-api.project1service.com` |
| Altwolia | 34 | 同一 Algolia 索引客户端；需从首页 `window.env` 取 Algolia token，部分站点前置 proxy |
| FAKNetwork | 5 | 同一 PHP 站点族的 session 抓取 |
| Reptyle | 1 | 共享 `scrape.py`（SayUncle 等引用） |

## 所需宿主能力

| 能力 | 规则数 | 含义 |
| --- | ---: | --- |
| token | 74 | 从首页/响应中提取 API token 或 CSRF（含 Algolia token） |
| graphql | 49 | 通过 GraphQL 端点查询 |
| algolia | 35 | 通过 Algolia 搜索/索引 API 查询 |
| session | 27 | 需要跨请求保持 `requests.Session` |
| cloudscraper | 10 | 使用 cloudscraper 规避验证 |
| proxy | 4 | 代码中检测到 `proxy`/FlareSolverr 依赖 |
| curl_cffi | 2 | 使用 curl_cffi 浏览器指纹 |

## 方法覆盖

| 方法 | 规则数 |
| --- | ---: |
| sceneByURL | 134 |
| sceneByName | 95 |
| sceneByQueryFragment | 98 |
| sceneByFragment | 106 |
| galleryByURL | 72 |
| galleryByFragment | 59 |
| performerByURL | 92 |
| performerByName | 83 |
| performerByFragment | 75 |
| groupByURL | 49 |
| imageByURL | 2 |
| imageByFragment | 4 |

## 分批建议

| 批次 | 范围 | 规则数 | 前置条件 |
| --- | --- | ---: | --- |
| A | AyloAPI 共享客户端（影视/演员/图库/search 已完成；group 不迁移） | 35 | 已完成（`tools/stash_aylo.mjs`） |
| B | Altwolia 共享 Algolia 客户端（影视/演员/图库/search 已完成；group 不迁移） | 34 | 已完成（`tools/stash_altwolia.mjs`） |
| C | 独立/小簇脚本（py_common + 标准库 HTTP） | 73 | 进行中：FAKNetwork 5 规则（`tools/stash_faknetworks.mjs`）与 FetishKitsch/Williamhiggins 2、Redgifs 1、MilitaryClassified/VNAGirls 2、SARJ-LLC 1、ModelCentroAPI 1、Fundorado 1、AMAMultimedia 1、AuntJudys 1、AVMoo 1、Got2Pee 1、RealJamVR 1、PetersKingdom 1、NoodleDude 1、MilkyCat 1、Babepedia 1、Fit18 1、AnimeCharactersDatabase 1、KB Productions 1、AnalVids 1、MilfVR 1、RealityLovers 1、PremiumBukkake 1、NastyClub 1、MarsMedia 1、BellesaPlus 1、CathysCraving 1、ExploitedTeens 1、GloryHoleSwallowMembers 1、Tokyohot 1、PornoLab 1、IFeelMyself 1、FantiaJp 1、AEBN 1 手写规则已完成，累计 40/73；其余待后续批次 |
| D | 需要 cloudscraper/curl_cffi/proxy/浏览器特殊驱动，待阶段 4 | 16 | 阶段 4 特殊驱动 |

> 说明：AyloAPI 与 Altwolia 规则已在阶段 5 非影视模型与接口就绪后完成影视/演员/图库/search
> 迁移；group 资源在本项目没有模型与接口，`groupByURL` 明确不迁移，不以影视实现冒充或
> 隐藏演员/图库数据。

## 逐规则清单

| 规则 | 共享模块 | 方法 | 宿主能力 | 批次 |
| --- | --- | --- | --- | --- |
| `Babes/Babes.yml` | AyloAPI | sceneByURL, sceneByName, sceneByQueryFragment, sceneByFragment, galleryByURL, performerByURL, performerByName, performerByFragment, groupByURL | graphql, token | A |
| `BangBros/BangBros.yml` | AyloAPI | sceneByURL, sceneByName, sceneByQueryFragment, sceneByFragment, galleryByURL, galleryByFragment, performerByURL, performerByName, performerByFragment, groupByURL | graphql, token | A |
| `BlackMaleMe/BlackMaleMe.yml` | AyloAPI | sceneByURL, sceneByName, sceneByQueryFragment, sceneByFragment | graphql, token | A |
| `Brazzers/Brazzers.yml` | AyloAPI | sceneByURL, sceneByName, sceneByQueryFragment, sceneByFragment, galleryByURL, galleryByFragment, performerByURL, performerByName, performerByFragment, groupByURL | graphql, token | A |
| `Bromo/Bromo.yml` | AyloAPI | sceneByURL, sceneByName, sceneByQueryFragment, sceneByFragment, galleryByURL, galleryByFragment, performerByURL, performerByName, performerByFragment, groupByURL | graphql, token | A |
| `CzechHunter/CzechHunter.yml` | AyloAPI | sceneByURL, sceneByName, sceneByQueryFragment, sceneByFragment, galleryByURL, galleryByFragment, performerByURL, performerByName, performerByFragment, groupByURL | graphql, token | A |
| `Deviante/Deviante.yml` | AyloAPI | sceneByURL, sceneByName, sceneByQueryFragment, sceneByFragment, galleryByURL, galleryByFragment, performerByURL, performerByName, performerByFragment, groupByURL | graphql, token | A |
| `DigitalPlayground/DigitalPlayground.yml` | AyloAPI | sceneByURL, sceneByName, sceneByQueryFragment, sceneByFragment, galleryByURL, galleryByFragment, performerByURL, performerByName, performerByFragment, groupByURL | graphql, token | A |
| `Erito/Erito.yml` | AyloAPI | sceneByURL, sceneByName, sceneByQueryFragment, sceneByFragment, galleryByURL, performerByURL, performerByName, performerByFragment, groupByURL | graphql, token | A |
| `FakeHub/FakeHub.yml` | AyloAPI | sceneByURL, sceneByName, sceneByQueryFragment, sceneByFragment, galleryByURL, galleryByFragment, performerByURL, performerByName, performerByFragment, groupByURL | graphql, token | A |
| `GayWire/GayWire.yml` | AyloAPI | sceneByURL, sceneByName, sceneByQueryFragment, sceneByFragment, galleryByURL, galleryByFragment, performerByURL, performerByName, performerByFragment, groupByURL | graphql, token | A |
| `HentaiPros/HentaiPros.yml` | AyloAPI | sceneByURL, sceneByName, sceneByQueryFragment, sceneByFragment, performerByURL, performerByName, performerByFragment, groupByURL | graphql, token | A |
| `Killergram/Killergram.yml` | AyloAPI | sceneByURL, sceneByName, sceneByQueryFragment, sceneByFragment, galleryByURL | graphql, token | A |
| `LetsDoeIt/LetsDoeIt.yml` | AyloAPI | sceneByURL, sceneByName, sceneByQueryFragment, sceneByFragment, galleryByURL, performerByURL, performerByName, performerByFragment, groupByURL | graphql, token | A |
| `Men/Men.yml` | AyloAPI | sceneByURL, sceneByName, sceneByQueryFragment, sceneByFragment, galleryByURL, galleryByFragment, performerByURL, performerByName, performerByFragment, groupByURL | graphql, token | A |
| `MetroHD/MetroHD.yml` | AyloAPI | sceneByURL, sceneByName, sceneByQueryFragment, sceneByFragment, galleryByURL, galleryByFragment, performerByURL, performerByName, performerByFragment, groupByURL | graphql, token | A |
| `MileHighMedia_BiandTrans/MileHighMedia_BiandTrans.yml` | AyloAPI | sceneByURL, sceneByName, sceneByQueryFragment, sceneByFragment, galleryByURL, galleryByFragment, performerByURL, performerByName, performerByFragment, groupByURL | graphql, token | A |
| `MileHighMedia_Gay/MileHighMedia_Gay.yml` | AyloAPI | sceneByURL, sceneByName, sceneByQueryFragment, sceneByFragment, galleryByURL, galleryByFragment, performerByURL, performerByName, performerByFragment, groupByURL | graphql, token | A |
| `MileHighMedia_Straight/MileHighMedia_Straight.yml` | AyloAPI | sceneByURL, sceneByName, sceneByQueryFragment, sceneByFragment, galleryByURL, galleryByFragment, performerByURL, performerByName, performerByFragment, groupByURL | graphql, token | A |
| `Mofos/Mofos.yml` | AyloAPI | sceneByURL, sceneByName, sceneByQueryFragment, sceneByFragment, galleryByURL, galleryByFragment, performerByURL, performerByName, performerByFragment, groupByURL | graphql, token | A |
| `NextDoorHobby/NextDoorHobby.yml` | AyloAPI | sceneByURL, sceneByName, sceneByQueryFragment, sceneByFragment, galleryByURL, galleryByFragment, performerByURL, performerByName, performerByFragment | graphql, token | A |
| `PropertySex/PropertySex.yml` | AyloAPI | sceneByURL, sceneByName, sceneByQueryFragment, sceneByFragment, galleryByURL, galleryByFragment, performerByURL, performerByName, performerByFragment, groupByURL | graphql, token | A |
| `RealityDudes/RealityDudes.yml` | AyloAPI | sceneByURL, sceneByName, sceneByQueryFragment, sceneByFragment, galleryByURL, galleryByFragment, performerByURL, performerByName, performerByFragment | graphql, token | A |
| `RealityKings/RealityKings.yml` | AyloAPI | sceneByURL, sceneByName, sceneByQueryFragment, sceneByFragment, galleryByURL, galleryByFragment, performerByURL, performerByName, performerByFragment | graphql, token | A |
| `SeanCody/SeanCody.yml` | AyloAPI | sceneByURL, sceneByName, sceneByQueryFragment, sceneByFragment, galleryByURL, galleryByFragment, performerByURL, performerByName, performerByFragment | graphql, token | A |
| `SexyHub/SexyHub.yml` | AyloAPI | sceneByURL, sceneByName, sceneByQueryFragment, sceneByFragment, galleryByURL, galleryByFragment, performerByURL, performerByName, performerByFragment | graphql, token | A |
| `Squirted/Squirted.yml` | AyloAPI | sceneByURL, sceneByName, sceneByQueryFragment, sceneByFragment, galleryByURL, performerByURL, performerByName, performerByFragment | graphql, token | A |
| `TransAngels/TransAngels.yml` | AyloAPI | sceneByURL, sceneByName, sceneByQueryFragment, sceneByFragment, galleryByURL, galleryByFragment, performerByURL, performerByName, performerByFragment | graphql, token | A |
| `TrueAmateurs/TrueAmateurs.yml` | AyloAPI | sceneByURL, sceneByName, sceneByQueryFragment, sceneByFragment, galleryByURL, performerByURL, performerByName, performerByFragment | graphql, token | A |
| `Tube8Vip/Tube8Vip.yml` | AyloAPI | sceneByURL, sceneByName, sceneByQueryFragment, sceneByFragment, galleryByURL, galleryByFragment, performerByURL, performerByName, performerByFragment | graphql, token | A |
| `Twistys/Twistys.yml` | AyloAPI | sceneByURL, sceneByName, sceneByQueryFragment, sceneByFragment, galleryByURL, galleryByFragment, performerByURL, performerByName, performerByFragment | graphql, token | A |
| `Voyr/Voyr.yml` | AyloAPI | sceneByURL, sceneByName, sceneByQueryFragment, sceneByFragment, galleryByURL, performerByURL, performerByName, performerByFragment | graphql, token | A |
| `WhyNotBi/WhyNotBi.yml` | AyloAPI | sceneByURL, sceneByName, sceneByQueryFragment, sceneByFragment, galleryByURL, galleryByFragment, performerByURL, performerByName, performerByFragment | graphql, token | A |
| `mypervyfamily/mypervyfamily.yml` | AyloAPI | sceneByURL, sceneByName, sceneByQueryFragment, sceneByFragment, galleryByURL, galleryByFragment, performerByURL, performerByName, performerByFragment | graphql, token | A |
| `touchmywife/touchmywife.yml` | AyloAPI | sceneByURL, sceneByName, sceneByQueryFragment, sceneByFragment, galleryByURL, galleryByFragment, performerByURL, performerByName, performerByFragment | graphql, token | A |
| `ASGMax/ASGMax.yml` | Altwolia | sceneByURL, sceneByName, sceneByQueryFragment, sceneByFragment, performerByURL, performerByName, performerByFragment, groupByURL | algolia, token | B |
| `ActiveDuty/ActiveDuty.yml` | Altwolia | sceneByURL, sceneByName, sceneByQueryFragment, sceneByFragment, galleryByURL, galleryByFragment, performerByURL, performerByName, performerByFragment | algolia, token | B |
| `AdultTime/AdultTime.yml` | Altwolia | sceneByURL, sceneByName, sceneByQueryFragment, sceneByFragment, galleryByURL, galleryByFragment, performerByURL, performerByName, performerByFragment, groupByURL | algolia, token | B |
| `BSkow/BSkow.yml` | Altwolia | sceneByURL, sceneByName, sceneByQueryFragment, sceneByFragment, galleryByURL, galleryByFragment, performerByURL, performerByName, performerByFragment, groupByURL | algolia, token | B |
| `Biphoria/Biphoria.yml` | Altwolia | sceneByURL, sceneByName, sceneByQueryFragment, sceneByFragment, galleryByURL, groupByURL | algolia, token | B |
| `Blowpass/Blowpass.yml` | Altwolia | sceneByURL, sceneByName, sceneByQueryFragment, sceneByFragment, galleryByURL, galleryByFragment, performerByURL, performerByName, performerByFragment | algolia, token | B |
| `BurningAngel/BurningAngel.yml` | Altwolia | sceneByURL, sceneByName, sceneByQueryFragment, sceneByFragment, galleryByURL, galleryByFragment, performerByURL, performerByName, performerByFragment | algolia, token | B |
| `ChaosMen/ChaosMen.yml` | Altwolia | sceneByURL, sceneByName, sceneByQueryFragment, sceneByFragment, performerByURL, performerByName, performerByFragment | algolia, token | B |
| `DogfartNetwork/DogfartNetwork.yml` | Altwolia | sceneByURL, sceneByName, sceneByQueryFragment, sceneByFragment, galleryByURL, galleryByFragment, performerByURL, performerByName, performerByFragment | algolia, token | B |
| `EvilAngel/EvilAngel.yml` | Altwolia | sceneByURL, sceneByName, sceneByQueryFragment, sceneByFragment, galleryByURL, galleryByFragment, performerByURL, performerByName, performerByFragment, groupByURL | algolia, token | B |
| `FalconStudios/FalconStudios.yml` | Altwolia | sceneByURL, sceneByName, sceneByQueryFragment, sceneByFragment, performerByURL, performerByName, performerByFragment, groupByURL | algolia, token | B |
| `FistingInferno/FistingInferno.yml` | Altwolia | sceneByURL, sceneByName, sceneByQueryFragment, sceneByFragment, galleryByURL, galleryByFragment, performerByURL, performerByName, performerByFragment, groupByURL | algolia, token | B |
| `GangBangCreampie/GangBangCreampie.yml` | Altwolia | sceneByURL, sceneByName, sceneByQueryFragment, sceneByFragment, galleryByURL | algolia, token | B |
| `GenderXFilms/GenderXFilms.yml` | Altwolia | sceneByURL, sceneByName, sceneByQueryFragment, sceneByFragment, galleryByURL, galleryByFragment, performerByURL, performerByName, performerByFragment, groupByURL | algolia, token | B |
| `Girlfriendsfilms/Girlfriendsfilms.yml` | Altwolia | sceneByURL, sceneByName, sceneByQueryFragment, sceneByFragment, galleryByURL, performerByURL, performerByName, performerByFragment, groupByURL | algolia, token | B |
| `Gloryholesecrets/Gloryholesecrets.yml` | Altwolia | sceneByURL, sceneByName, sceneByQueryFragment, sceneByFragment, galleryByURL, performerByURL, performerByName, performerByFragment | algolia, token | B |
| `HotHouse/HotHouse.yml` | Altwolia | sceneByURL, sceneByName, sceneByQueryFragment, sceneByFragment, performerByURL, performerByName, performerByFragment, groupByURL | algolia, token | B |
| `InterracialVision/Interracialvision.yml` | Altwolia | sceneByURL, sceneByName, sceneByQueryFragment, sceneByFragment, galleryByURL, performerByURL, performerByName, performerByFragment | algolia, token | B |
| `LFactor/LFactor.yml` | Altwolia | sceneByURL, sceneByName, sceneByQueryFragment, sceneByFragment, galleryByURL, galleryByFragment, performerByURL, performerByName, performerByFragment, groupByURL | algolia, token | B |
| `LethalHardcore/LethalHardcore.yml` | Altwolia | sceneByURL, sceneByName, sceneByQueryFragment, sceneByFragment, galleryByURL, performerByURL, performerByName, performerByFragment, groupByURL | algolia, token | B |
| `Maskurbate/Maskurbate.yml` | Altwolia | sceneByURL, sceneByName, sceneByQueryFragment, sceneByFragment, galleryByURL, galleryByFragment, performerByURL, performerByName, performerByFragment | algolia, token | B |
| `NextDoorStudios/NextDoorStudios.yml` | Altwolia | sceneByURL, sceneByName, sceneByQueryFragment, sceneByFragment, galleryByURL, galleryByFragment, performerByURL, performerByName, performerByFragment, groupByURL | algolia, token | B |
| `OpenLife/OpenLife.yml` | Altwolia | sceneByURL, sceneByName, sceneByQueryFragment, sceneByFragment, galleryByURL, galleryByFragment, performerByURL, performerByName, performerByFragment | algolia, token | B |
| `PlayboyTV/PlayboyTV.yml` | Altwolia | sceneByURL | algolia, token | B |
| `PrideStudios/PrideStudios.yml` | Altwolia | sceneByURL, sceneByName, sceneByQueryFragment, sceneByFragment, galleryByURL, galleryByFragment, performerByURL, performerByName, performerByFragment | algolia, token | B |
| `RagingStallion/RagingStallion.yml` | Altwolia | sceneByURL, sceneByName, sceneByQueryFragment, sceneByFragment, galleryByURL, galleryByFragment, performerByURL, performerByName, performerByFragment, groupByURL | algolia, token | B |
| `RoccoSiffredi/RoccoSiffredi.yml` | Altwolia | sceneByURL, sceneByName, sceneByQueryFragment, sceneByFragment, galleryByURL, galleryByFragment, performerByURL, performerByName, performerByFragment, groupByURL | algolia, token | B |
| `TabooHeat/TabooHeat.yml` | Altwolia | sceneByURL, sceneByName, sceneByQueryFragment, sceneByFragment, galleryByURL, galleryByFragment, performerByURL, performerByName, performerByFragment | algolia, token | B |
| `VirtualRealPorn/VirtualRealPorn.yml` | Altwolia | sceneByURL, sceneByName, sceneByQueryFragment, sceneByFragment, galleryByURL, galleryByFragment, performerByURL, performerByName, performerByFragment | algolia, token | B |
| `Wicked/Wicked.yml` | Altwolia | sceneByURL, sceneByName, sceneByQueryFragment, sceneByFragment, galleryByURL, galleryByFragment, performerByURL, performerByName, performerByFragment, groupByURL | algolia, token | B |
| `disruptivefilms/disruptivefilms.yml` | Altwolia | sceneByURL, sceneByName, sceneByQueryFragment, sceneByFragment, galleryByURL, galleryByFragment, performerByURL, performerByName, performerByFragment, groupByURL | algolia, token | B |
| `filthykings/filthykings.yml` | Altwolia | sceneByURL, sceneByName, sceneByQueryFragment, sceneByFragment, galleryByURL, galleryByFragment, performerByURL, performerByName, performerByFragment | algolia, token | B |
| `xEmpire/xEmpire.yml` | Altwolia | sceneByURL, sceneByName, sceneByQueryFragment, sceneByFragment, galleryByURL, galleryByFragment, performerByURL, performerByName, performerByFragment, groupByURL | algolia, token | B |
| `zerotolerancefilms/zerotolerancefilms.yml` | Altwolia | sceneByURL, sceneByName, sceneByQueryFragment, sceneByFragment, galleryByURL, galleryByFragment, performerByURL, performerByName, performerByFragment, groupByURL | algolia, token | B |
| `AEBN/AEBN.yml` | — | sceneByURL, performerByURL, groupByURL | session | C |
| `AMAMultimedia/AMAMultimedia.yml` | — | sceneByURL | — | C |
| `AVMoo/AVMoo.yml` | — | sceneByURL, performerByURL, groupByURL | — | C |
| `AnalVids/AnalVids.yml` | — | sceneByURL, sceneByFragment, performerByURL | — | C |
| `AnimeCharactersDatabase/AnimeCharactersDatabase.yml` | — | performerByURL, performerByName | — | C |
| `AuntJudys/AuntJudys.yml` | — | sceneByURL | — | C |
| `Babepedia/Babepedia.yml` | — | performerByURL, performerByName | — | C |
| `BellesaPlus/BellesaPlus.yml` | — | sceneByURL | — | C |
| `CathysCraving/CathysCraving.yml` | — | sceneByURL, sceneByQueryFragment | — | C |
| `Clips4Sale/Clips4Sale.yml` | — | sceneByURL, sceneByName, sceneByQueryFragment, sceneByFragment, performerByURL, performerByName, performerByFragment | graphql, session | C |
| `ComicInfoXML/ComicInfoXML.yml` | — | galleryByFragment | graphql | C |
| `CopyFromScene/CopyFromScene.yml` | — | galleryByFragment | graphql | C |
| `CopyMetadata/CopyMetadata.yml` | — | sceneByFragment, galleryByFragment, performerByFragment | graphql | C |
| `CopyToGallery/CopyToGallery.yml` | — | sceneByFragment | graphql | C |
| `CopyToImages/CopyToImages.yml` | — | galleryByFragment | graphql | C |
| `D2Pass/Kin8tengoku.yml` | — | sceneByURL | session | C |
| `DownloadPass/DownloadPass.yml` | — | sceneByURL, performerByURL, groupByURL | session | C |
| `EmbeddedMetadata/EmbeddedMetadata.yml` | — | imageByFragment | — | C |
| `Erotik/Erotik.yml` | — | groupByURL | — | C |
| `Ersties/Ersties.yml` | — | sceneByURL, performerByURL, groupByURL | session | C |
| `ExploitedTeens/ExploitedTeens.yml` | — | sceneByURL, sceneByQueryFragment | — | C |
| `FaKings/FaKings.yml` | FAKNetwork | sceneByURL, sceneByName, sceneByQueryFragment, sceneByFragment | session | C |
| `FantiaJp/FantiaJp.yml` | — | sceneByURL, galleryByURL | session, token | C |
| `FetishKitsch/FetishKitsch.yml` | — | sceneByURL | — | C |
| `FileMetadata/FileMetadata.yml` | — | sceneByFragment | — | C |
| `FileMetadata_Windows/FileMetadata_Windows.yml` | — | sceneByFragment | — | C |
| `Filename/Filename.yml` | — | sceneByFragment | graphql | C |
| `Fit18/Fit18.yml` | — | sceneByURL, performerByURL | graphql | C |
| `Fundorado/Fundorado.yml` | — | sceneByURL | — | C |
| `GGFetishMedia/GGFetishMedia.yml` | — | sceneByURL | — | C |
| `GloryHoleSwallowMembers/GloryHoleSwallowMembers.yml` | — | sceneByURL | — | C |
| `Got2Pee/Got2Pee.yml` | — | sceneByURL | — | C |
| `IFeelMyself/IFeelMyself.yml` | — | sceneByURL, sceneByName, sceneByQueryFragment, sceneByFragment, performerByName | session | C |
| `Jellyfin/Jellyfin.yml` | — | sceneByURL, sceneByName, sceneByQueryFragment, sceneByFragment, performerByURL, performerByName, performerByFragment, groupByURL | — | C |
| `KBProductions/KBProductions.yml` | — | sceneByURL, performerByURL | — | C |
| `LadyboyGold/LadyboyGold.yml` | — | sceneByURL, sceneByName, sceneByQueryFragment, sceneByFragment, galleryByURL, galleryByFragment, performerByURL, performerByName, performerByFragment | — | C |
| `MadLifes/MadLifes.yml` | FAKNetwork | sceneByURL, sceneByName, sceneByQueryFragment, sceneByFragment | session | C |
| `MarsMedia/MarsMedia.yml` | — | sceneByURL, sceneByName, sceneByQueryFragment, sceneByFragment, galleryByURL, performerByURL, performerByName, performerByFragment | — | C |
| `MilfVR/MilfVR.yml` | — | sceneByName, sceneByQueryFragment | session, token | C |
| `MilitaryClassified/MilitaryClassified.yml` | — | sceneByURL | — | C |
| `MilkyCat/MilkyCat.yml` | — | sceneByURL, sceneByName, sceneByQueryFragment, sceneByFragment | session | C |
| `ModelCentroAPI/ModelCentroAPI.yml` | — | sceneByURL | — | C |
| `MyMemberSite/MyMemberSite.yml` | — | sceneByURL, sceneByFragment, galleryByURL, galleryByFragment | session | C |
| `NakedSword/NakedSword.yml` | — | sceneByURL, groupByURL | — | C |
| `NastyClub/NastyClub.yml` | — | sceneByURL, sceneByName, sceneByQueryFragment, sceneByFragment | session | C |
| `NewMFX/NewMFX.yml` | — | sceneByURL, sceneByName, sceneByQueryFragment | session, token | C |
| `Nigged/Nigged.yml` | FAKNetwork | sceneByURL, sceneByName, sceneByQueryFragment, sceneByFragment | session | C |
| `NoodleDude/NoodleDude.yml` | — | sceneByURL, performerByURL | session | C |
| `OnlyHaven/OnlyHaven.yml` | — | sceneByURL, sceneByFragment, galleryByURL, galleryByFragment, imageByURL, imageByFragment | session | C |
| `PepePorn/PepePorn.yml` | FAKNetwork | sceneByURL, sceneByName, sceneByQueryFragment, sceneByFragment | session | C |
| `PetersKingdom/PetersKingdom.yml` | — | sceneByURL | session | C |
| `PlayboyPlus/PlayboyPlus.yml` | — | sceneByURL, galleryByURL, performerByURL, performerByName | algolia, token | C |
| `PornerMates/PornerMates.yml` | FAKNetwork | sceneByURL, sceneByName, sceneByQueryFragment, sceneByFragment | session | C |
| `PornoLab/pornolab.yml` | — | sceneByURL, sceneByFragment, groupByURL | — | C |
| `PremiumBukkake/PremiumBukkake.yml` | — | sceneByURL | session | C |
| `RealityLovers/RealityLovers.yml` | — | sceneByURL, sceneByName, sceneByQueryFragment, sceneByFragment, performerByURL | session | C |
| `RealjamVR/RealJamVR.yml` | — | sceneByURL, sceneByName, sceneByQueryFragment, galleryByURL, performerByURL | — | C |
| `Redgifs/Redgifs.yml` | — | sceneByURL, sceneByName, sceneByQueryFragment, sceneByFragment, imageByURL, imageByFragment | session | C |
| `SARJ-LLC/SARJ-LLC.yml` | — | sceneByURL, sceneByName, sceneByQueryFragment, sceneByFragment, galleryByURL, galleryByFragment, performerByURL, performerByName, performerByFragment | — | C |
| `ScrapeWithURL/ScrapeWithURL.yml` | — | sceneByFragment | graphql | C |
| `ShokoAPI/ShokoAPI.yml` | — | sceneByFragment | session | C |
| `Sidecar/Sidecar.yml` | — | sceneByFragment, galleryByFragment, imageByFragment | graphql | C |
| `TheEnglishMansion/TheEnglishMansion.yml` | — | sceneByURL, performerByURL | session | C |
| `Tokyohot/Tokyohot.yml` | — | sceneByURL, sceneByFragment | — | C |
| `VNAGirls/VNAGirls.yml` | — | sceneByURL | — | C |
| `WAPdB/WAPdB.yml` | — | performerByURL, performerByName, performerByFragment | — | C |
| `Williamhiggins/Williamhiggins.yml` | — | sceneByURL | — | C |
| `multiscrape/multiscrape.yml` | — | performerByName, performerByFragment | graphql | C |
| `performer-image-by-scene/performer-image-by-scene.yml` | — | performerByName, performerByFragment | graphql | C |
| `stash-sqlite/stash-sqlite.yml` | — | performerByName, performerByFragment | — | C |
| `torrent/torrent.yml` | — | sceneByName, sceneByQueryFragment, sceneByFragment | graphql | C |
| `vixenNetwork/vixenNetwork.yml` | — | sceneByURL, sceneByName, sceneByQueryFragment, sceneByFragment | graphql | C |
| `xbvrdb/xbvrdb.yml` | — | sceneByFragment, galleryByFragment | — | C |
| `AShemaleTube/AShemaleTube.yml` | — | sceneByURL, sceneByQueryFragment, performerByURL | curl_cffi, session | D |
| `Affect3DStore/Affect3DStore.yml` | — | sceneByURL, sceneByName, sceneByQueryFragment, sceneByFragment | proxy | D |
| `AniDB/AniDB.yml` | — | sceneByURL, sceneByName, sceneByQueryFragment, sceneByFragment, performerByURL, performerByName, groupByURL | proxy | D |
| `BaitBuddies/BaitBuddies.yml` | — | sceneByURL, performerByURL | cloudscraper | D |
| `GEVI/GEVI.yml` | — | sceneByURL, sceneByFragment, performerByURL, performerByName, performerByFragment, groupByURL | cloudscraper | D |
| `IMDB/IMDB.yml` | — | sceneByURL, performerByURL, performerByName, groupByURL | proxy | D |
| `Iwara/Iwara.yml` | — | sceneByURL, sceneByName, sceneByQueryFragment, sceneByFragment | cloudscraper | D |
| `JavLibrary_python/JavLibrary_python.yml` | — | sceneByURL, sceneByName, sceneByQueryFragment, sceneByFragment | proxy | D |
| `Loyalfans/Loyalfans.yml` | — | sceneByURL, sceneByName, sceneByQueryFragment | cloudscraper | D |
| `Minnano-AV/Minnano-AV-JP.yml` | — | performerByURL, performerByName | cloudscraper | D |
| `Minnano-AV/Minnano-AV.yml` | — | performerByURL, performerByName | cloudscraper | D |
| `MissaX/MissaX.yml` | — | sceneByURL | cloudscraper | D |
| `NaughtyAmerica/NaughtyAmerica.yml` | — | sceneByURL, galleryByURL | cloudscraper | D |
| `Reptyle/Reptyle.yml` | — | sceneByURL, sceneByName, sceneByQueryFragment, sceneByFragment | cloudscraper | D |
| `SayUncle/SayUncle.yml` | Reptyle | sceneByURL, sceneByName, sceneByQueryFragment, sceneByFragment | cloudscraper | D |
| `TheScoreGroup/TheScoreGroup.yml` | — | sceneByURL, galleryByURL, performerByURL, performerByName | curl_cffi, session, token | D |
