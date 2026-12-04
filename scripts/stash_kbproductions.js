// SPDX-License-Identifier: AGPL-3.0-only
// Adapted from stashapp/CommunityScrapers scrapers/KBProductions/KBProductions.py
// and KBProductions.yml.
// Upstream commit: 1564334cf827c97e9d5c0a247823b6eedac444ca.
// Upstream sha256: KBProductions.py a0fd98ec8a8abfc0aed0baaf50f2fa084fe05263adbf683e1328acd676e0496b,
//                 KBProductions.yml f6f209a5056e82a660f06e5e6a17f4a1b768a1305cbc7a9883e02a0e8dcce4c9.
// Modified: native QuickJS port. Every site in this network renders Next.js
// pages whose `__NEXT_DATA__` JSON is read through the controlled fetch bridge.
// The upstream `guess_nationality` demonym table and the studio-name map are
// embedded verbatim.
// Notes (limitations):
//   - There is no group resource, so the playlist/trailer-`groups` output is
//     dropped; scene data is unaffected.
//   - `looks_like_image` byte sniffing is unavailable (the bridge returns UTF-8
//     text, not raw bytes); scene covers are accepted only by file extension,
//     so extensionless image covers that upstream sniffed are dropped.
//   - `follow_legacy_redirect` only affected BareTwinks' retired tour URLs and
//     needs the final redirect URL, which the bridge does not expose; those
//     legacy links are no longer rewritten.
//   - `torso_variant` (a HEAD probe against the image CDN) is dropped, so the
//     performer image is the thumbnail URL upstream falls back to.
//   - Scene performer URLs and `code`, and performer `tags`, `penis_length`
//     and `circumcised`, have no field in the target models and are dropped.
import { clean, http, item } from "@media/core";

const GENDERS = new Set(["male", "female", "transgender_male", "transgender_female", "intersex", "non_binary", "unknown"]);
const STUDIO_USES_IMPERIAL = new Set(["blakemason.com", "joeschmoevideos.com", "jizzaddiction.com", "shehergirls.com"]);
const DEFAULT_IMAGE_EXT = /\.(jpg|jpeg|png)$/i;

const STUDIO_MAP = {
  "2girls1camera.com": "2 Girls 1 Camera",
  "ad4x.com": "AD4X",
  "allanal.com": "All Anal",
  "alterotic.com": "Alt Erotic",
  "amazingfilms.com": "Amazing Films",
  "analonly.com": "Anal Only",
  "analjesse.com": "Anal Jesse",
  "beddableboys.com": "Beddable Boys",
  "baretwinks.com": "BareTwinks",
  "bemefi.com": "Bemefi",
  "benefitmonkey.com": "Benefit Monkey",
  "bestbareback.com": "Best Bareback",
  "biggulpgirls.com": "Big Gulp Girls",
  "bjraw.com": "BJ Raw",
  "blackbullchallenge.com": "Black Bull Challenge",
  "blakemason.com": "Blake Mason",
  "blakemason-after-hours.com": "Blake Mason",
  "boppingbabes.com": "Bopping Babes",
  "boycrush.com": "BoyCrush",
  "cannonprod.com": "Cannon Productions",
  "collectivecorruption.com": "Collective Corruption",
  "comeinside.com": "Come Inside",
  "cosplayxgirls.com": "CosplayXGirls",
  "cougarseason.com": "Cougar Season",
  "creampiethais.com": "Creampie Thais",
  "darkshade.com": "Darkshade",
  "members.darkshade.com": "Darkshade",
  "deepthroatsirens.com": "Deepthroat Sirens",
  "dickhddaily.com": "DickHDDaily",
  "diredesires.com": "Dire Desires",
  "dirtyauditions.com": "Dirty Auditions",
  "divine-dd.com": "Divine-DD",
  "doggvision.com": "DoggVision",
  "downblousejerk.com": "Downblouse Jerk",
  "dripdropprod.net": "DripDrip",
  "edwardjames.com": "Edward James",
  "emonetwork.com": "EmoNetwork",
  "emotwinks.com": "Emo Twinks",
  "exposedemos.com": "Exposed Emos",
  "facialsforever.com": "Facials Forever",
  "fantasypov.com": "FantasyPOV",
  "freakmobhardcore.com": "FreakMob Hardcore",
  "freakmobmedia.com": "FreakMob Media",
  "gaylifenetwork.com": "GayLifeNetwork",
  "gogobarauditions.com": "Gogo Bar Auditions",
  "gogoworldporn.com": "GoGo World Porn",
  "gotfilled.com": "Got Filled",
  "hardwerk.com": "HardWerk",
  "hobybuchanon.com": "Hoby Buchanon",
  "homoemo.com": "Homo Emo",
  "homoscene.com": "Homo Scene",
  "inkedpov.com": "Inked POV",
  "inmelanin.com": "InMelanin",
  "inserted.com": "Inserted",
  "jamie-young.com": "Jamie Young",
  "jav888.com": "JAV888",
  "tour.javhub.com": "JavHub",
  "jizzaddiction.com": "Jizz Addiction",
  "joeschmoevideos.com": "Joe Schmoe Videos",
  "johnnyrapid.com": "Johnny Rapid",
  "labelladx.com": "La BellaDX",
  "lildsplayhouse.com": "Lil D's Playhouse",
  "slutwife.labelladx.com": "La BellaDX",
  "lady-sonia.com": "Lady Sonia",
  "legendaryx.com": "Legendary X",
  "lezkey.com": "LezKey",
  "lingerietales.com": "Lingerie Tales",
  "lollipoptwinks.com": "Lollipop Twinks",
  "lucidflix.com": "LucidFlix",
  "lukecooperx.com": "Luke CooperX",
  "machofactory.com": "Macho Factory",
  "madbros-stream.b-cdn.net": "MadBros",
  "mariskax.com": "MariskaX",
  "meanfeetfetish.com": "Mean Feet Fetish",
  "milflicious.com": "Milflicious",
  "members.hobybuchanon.com": "Hoby Buchanon",
  "nastydaddy.com": "Nasty Daddy",
  "nickmarxx.com": "Nick Marxx",
  "nikkizee.com": "Nikki Zee",
  "nylonperv.com": "Nylon Perv",
  "nympho.com": "Nympho",
  "pascalssubsluts.com": "Pascals Sub Sluts",
  "passionpov.com": "PassionPOV",
  "pervect.com": "Pervect",
  "poundedpetite.com": "Pounded Petite",
  "povperv.com": "POV Perv",
  "premium-nickmarxx.com": "Nick Marxx",
  "purgatoryx.com": "PurgatoryX",
  "queercrush.com": "QueerCrush",
  "realbikinigirls.com": "Real Bikini Girls",
  "red-xxx.com": "Red-XXX",
  "rickysroom.com": "Ricky's Room",
  "members.rickysroom.com": "Ricky's Room",
  "s3xus.com": "S3XUS",
  "seska.com": "Seska",
  "seska.paysite.com": "Seska",
  "severesexfilms.com": "Severe Sex Films",
  "sextapes.com": "SexTapes",
  "sexymodernbull.com": "Sexy Modern Bull",
  "shesbrandnew.com": "She's Brand New",
  "shehergirls.com": "SheHerGirls",
  "sidechick.com": "SIDECHICK",
  "suckthisdick.com": "Suck This Dick",
  "swallowed.com": "Swallowed",
  "teachtwinks.com": "Teach Twinks",
  "theartemixxx.com": "The ArtemiXXX",
  "topwebmodels.com": "Top Web Models",
  "topwebmodels-interviews.com": "TWM Interviews",
  "twm-porn-vault.com": "TWM Porn Vault",
  "trashyneverclassy.com": "Trashy Never Classy",
  "3rdwheel.toughlovex.com": "ToughLoveX",
  "drkarl.toughlovex.com": "ToughLoveX",
  "karlskasting.toughlovex.com": "ToughLoveX",
  "karlsworld.toughlovex.com": "ToughLoveX",
  "toughlove.toughlovex.com": "ToughLoveX",
  "trueanal.com": "True Anal",
  "twinklight.tv": "Twinklight",
  "twinkylicious.com": "Twinkylicious",
  "twmclassics.com": "TWM Classics",
  "upskirtjerk.com": "Upskirt Jerk",
  "vrhush.com": "VRHush",
  "wankitnow.com": "Wank It Now",
  "xful.com": "Xful",
  "xxxtryout.com": "XXX Tryout",
  "yesgirlz.com": "Yes Girlz",
  "yummycouple.com": "Yummy Couple",
  "z-filmz-originals.com": "Z-Filmz",
  "api.nyseedxxx.com": "NYSeed",
};

const NO_SITE_OF_THEIR_OWN = new Set(["3rdwheel.toughlovex.com", "blakemason-after-hours.com", "boycrush.com", "drkarl.toughlovex.com", "emotwinks.com", "exposedemos.com", "homoemo.com", "homoscene.com", "karlskasting.toughlovex.com", "karlsworld.toughlovex.com", "lollipoptwinks.com", "premium-nickmarxx.com", "seska.paysite.com", "slutwife.labelladx.com", "topwebmodels-interviews.com", "toughlove.toughlovex.com", "twm-porn-vault.com", "twmclassics.com"]);

const TOUR_DOMAIN = ["nympho", "allanal", "analonly", "2girls1camera", "biggulpgirls", "deepthroatsirens", "facialsforever", "mariskax", "poundedpetite", "povperv", "purgatoryx", "seska", "swallowed", "shesbrandnew", "topwebmodels", "toughlovex", "trueanal"];

const US_STATE_CODES = new Set(["ak", "al", "ar", "az", "ca", "co", "ct", "dc", "de", "fl", "ga", "hi", "ia", "id", "il", "in", "ks", "ky", "la", "ma", "md", "me", "mi", "mn", "mo", "ms", "mt", "nc", "nd", "ne", "nh", "nj", "nm", "nv", "ny", "oh", "ok", "or", "pa", "ri", "sc", "sd", "tn", "tx", "ut", "va", "vt", "wa", "wi", "wv", "wy"]);

const DEMONYMS = {
  "abkhaz": "Abkhazia",
  "abkhazian": "Abkhazia",
  "afghan": "Afghanistan",
  "african american": "USA",
  "albanian": "Albania",
  "algerian": "Algeria",
  "american samoan": "American Samoa",
  "american": "USA",
  "andorran": "Andorra",
  "angolan": "Angola",
  "anguillan": "Anguilla",
  "antarctic": "Antarctica",
  "antiguan": "Antigua and Barbuda",
  "argentine": "Argentina",
  "argentinian": "Argentina",
  "armenian": "Armenia",
  "aruban": "Aruba",
  "australian": "Australia",
  "austrian": "Austria",
  "azerbaijani": "Azerbaijan",
  "azeri": "Azerbaijan",
  "bahamian": "Bahamas",
  "bahraini": "Bahrain",
  "bangladeshi": "Bangladesh",
  "barbadian": "Barbados",
  "barbudan": "Antigua and Barbuda",
  "basotho": "Lesotho",
  "belarusian": "Belarus",
  "belgian": "Belgium",
  "belizean": "Belize",
  "beninese": "Benin",
  "beninois": "Benin",
  "bermudan": "Bermuda",
  "bermudian": "Bermuda",
  "bhutanese": "Bhutan",
  "biot": "British Indian Ocean Territory",
  "bissau-guinean": "Guinea-Bissau",
  "bolivian": "Bolivia",
  "bonaire": "Bonaire",
  "bonairean": "Bonaire",
  "bosnian": "Bosnia and Herzegovina",
  "botswanan": "Botswana",
  "bouvet island": "Bouvet Island",
  "brazilian": "Brazil",
  "british virgin island": "Virgin Islands, British",
  "british": "United Kingdom",
  "bruneian": "Brunei",
  "bulgarian": "Bulgaria",
  "burkinab\u00e9": "Burkina Faso",
  "burmese": "Burma",
  "burundian": "Burundi",
  "cabo verdean": "Cabo Verde",
  "cambodian": "Cambodia",
  "cameroonian": "Cameroon",
  "canadian": "Canada",
  "cantonese": "Hong Kong",
  "caymanian": "Cayman Islands",
  "central african": "Central African Republic",
  "chadian": "Chad",
  "channel island": "Guernsey",
  "chilean": "Chile",
  "chinese": "China",
  "christmas island": "Christmas Island",
  "cocos island": "Cocos (Keeling) Islands",
  "colombian": "Colombia",
  "comoran": "Comoros",
  "comorian": "Comoros",
  "congolese": "Congo",
  "cook island": "Cook Islands",
  "costa rican": "Costa Rica",
  "croatian": "Croatia",
  "cuban": "Cuba",
  "cura\u00e7aoan": "Cura\u00e7ao",
  "cypriot": "Cyprus",
  "czech": "Czech Republic",
  "danish": "Denmark",
  "djiboutian": "Djibouti",
  "dominican": "Dominican Republic",
  "dutch": "Netherlands",
  "ecuadorian": "Ecuador",
  "egyptian": "Egypt",
  "emirati": "United Arab Emirates",
  "emiri": "United Arab Emirates",
  "emirian": "United Arab Emirates",
  "english people": "England",
  "english": "England",
  "equatoguinean": "Equatorial Guinea",
  "equatorial guinean": "Equatorial Guinea",
  "eritrean": "Eritrea",
  "estonian": "Estonia",
  "ethiopian": "Ethiopia",
  "european": "European Union",
  "falkland island": "Falkland Islands",
  "faroese": "Faroe Islands",
  "fijian": "Fiji",
  "filipino": "Philippines",
  "finnish": "Finland",
  "formosan": "Taiwan",
  "french guianese": "French Guiana",
  "french polynesian": "French Polynesia",
  "french southern territories": "French Southern Territories",
  "french": "France",
  "futunan": "Wallis and Futuna",
  "gabonese": "Gabon",
  "gambian": "Gambia",
  "georgian": "Georgia",
  "german": "Germany",
  "ghanaian": "Ghana",
  "gibraltar": "Gibraltar",
  "greek": "Greece",
  "greenlandic": "Greenland",
  "grenadian": "Grenada",
  "guadeloupe": "Guadeloupe",
  "guamanian": "Guam",
  "guatemalan": "Guatemala",
  "guinean": "Guinea",
  "guyanese": "Guyana",
  "haitian": "Haiti",
  "heard island": "Heard Island and McDonald Islands",
  "hellenic": "Greece",
  "herzegovinian": "Bosnia and Herzegovina",
  "honduran": "Honduras",
  "hong kong": "Hong Kong",
  "hong konger": "Hong Kong",
  "hungarian": "Hungary",
  "icelandic": "Iceland",
  "indian": "India",
  "indonesian": "Indonesia",
  "iranian": "Iran",
  "iraqi": "Iraq",
  "irish": "Ireland",
  "israeli": "Israel",
  "israelite": "Israel",
  "italian": "Italy",
  "ivorian": "Ivory Coast",
  "jamaican": "Jamaica",
  "jan mayen": "Jan Mayen",
  "japanese": "Japan",
  "jordanian": "Jordan",
  "kazakh": "Kazakhstan",
  "kazakhstani": "Kazakhstan",
  "kenyan": "Kenya",
  "kirghiz": "Kyrgyzstan",
  "kirgiz": "Kyrgyzstan",
  "kiribati": "Kiribati",
  "korean": "South Korea",
  "kosovan": "Kosovo",
  "kosovar": "Kosovo",
  "kuwaiti": "Kuwait",
  "kyrgyz": "Kyrgyzstan",
  "kyrgyzstani": "Kyrgyzstan",
  "lao": "Lao People's Democratic Republic",
  "laotian": "Lao People's Democratic Republic",
  "latvian": "Latvia",
  "lebanese": "Lebanon",
  "lettish": "Latvia",
  "liberian": "Liberia",
  "libyan": "Libya",
  "liechtensteiner": "Liechtenstein",
  "lithuanian": "Lithuania",
  "luxembourg": "Luxembourg",
  "luxembourgish": "Luxembourg",
  "macanese": "Macau",
  "macedonian": "North Macedonia",
  "magyar": "Hungary",
  "mahoran": "Mayotte",
  "malagasy": "Madagascar",
  "malawian": "Malawi",
  "malaysian": "Malaysia",
  "maldivian": "Maldives",
  "malian": "Mali",
  "malinese": "Mali",
  "maltese": "Malta",
  "manx": "Isle of Man",
  "marshallese": "Marshall Islands",
  "martinican": "Martinique",
  "martiniquais": "Martinique",
  "mauritanian": "Mauritania",
  "mauritian": "Mauritius",
  "mcdonald islands": "Heard Island and McDonald Islands",
  "mexican": "Mexico",
  "moldovan": "Moldova",
  "monacan": "Monaco",
  "mongolian": "Mongolia",
  "montenegrin": "Montenegro",
  "montserratian": "Montserrat",
  "mon\u00e9gasque": "Monaco",
  "moroccan": "Morocco",
  "motswana": "Botswana",
  "mozambican": "Mozambique",
  "myanma": "Myanmar",
  "namibian": "Namibia",
  "nauruan": "Nauru",
  "nepalese": "Nepal",
  "nepali": "Nepal",
  "netherlandic": "Netherlands",
  "new caledonian": "New Caledonia",
  "new zealand": "New Zealand",
  "ni-vanuatu": "Vanuatu",
  "nicaraguan": "Nicaragua",
  "nigerian": "Nigeria",
  "nigerien": "Niger",
  "niuean": "Niue",
  "norfolk island": "Norfolk Island",
  "northern irish": "Northern Ireland",
  "northern marianan": "Northern Mariana Islands",
  "norwegian": "Norway",
  "omani": "Oman",
  "pakistani": "Pakistan",
  "palauan": "Palau",
  "palestinian": "Palestine",
  "panamanian": "Panama",
  "papua new guinean": "Papua New Guinea",
  "papuan": "Papua New Guinea",
  "paraguayan": "Paraguay",
  "persian": "Iran",
  "peruvian": "Peru",
  "philippine": "Philippines",
  "pitcairn island": "Pitcairn Islands",
  "polish": "Poland",
  "portuguese": "Portugal",
  "puerto rican": "Puerto Rico",
  "qatari": "Qatar",
  "romanian": "Romania",
  "russian": "Russia",
  "rwandan": "Rwanda",
  "saba": "Saba",
  "saban": "Saba",
  "sahraouian": "Western Sahara",
  "sahrawi": "Western Sahara",
  "sahrawian": "Western Sahara",
  "salvadoran": "El Salvador",
  "sammarinese": "San Marino",
  "samoan": "Samoa",
  "saudi arabian": "Saudi Arabia",
  "saudi": "Saudi Arabia",
  "scottish": "Scotland",
  "senegalese": "Senegal",
  "serbian": "Serbia",
  "seychellois": "Seychelles",
  "sierra leonean": "Sierra Leone",
  "singapore": "Singapore",
  "singaporean": "Singapore",
  "slovak": "Slovakia",
  "slovene": "Slovenia",
  "slovenian": "Slovenia",
  "solomon island": "Solomon Islands",
  "somali": "Somalia",
  "somalilander": "Somaliland",
  "south african": "South Africa",
  "south georgia island": "South Georgia and the South Sandwich Islands",
  "south ossetian": "South Ossetia",
  "south sandwich island": "South Georgia and the South Sandwich Islands",
  "south sudanese": "South Sudan",
  "spanish": "Spain",
  "sri lankan": "Sri Lanka",
  "sudanese": "Sudan",
  "surinamese": "Suriname",
  "svalbard resident": "Svalbard",
  "swati": "Eswatini",
  "swazi": "Eswatini",
  "swedish": "Sweden",
  "swiss": "Switzerland",
  "syrian": "Syrian Arab Republic",
  "taiwanese": "Taiwan",
  "tajikistani": "Tajikistan",
  "tanzanian": "Tanzania",
  "thai": "Thailand",
  "timorese": "Timor-Leste",
  "tobagonian": "Trinidad and Tobago",
  "togolese": "Togo",
  "tokelauan": "Tokelau",
  "tongan": "Tonga",
  "trinidadian": "Trinidad and Tobago",
  "tunisian": "Tunisia",
  "turkish": "Turkey",
  "turkmen": "Turkmenistan",
  "turks and caicos island": "Turks and Caicos Islands",
  "tuvaluan": "Tuvalu",
  "ugandan": "Uganda",
  "ukrainian": "Ukraine",
  "uruguayan": "Uruguay",
  "uzbek": "Uzbekistan",
  "uzbekistani": "Uzbekistan",
  "vanuatuan": "Vanuatu",
  "vatican": "Vatican City State",
  "venezuelan": "Venezuela",
  "vietnamese": "Vietnam",
  "wallis and futuna": "Wallis and Futuna",
  "wallisian": "Wallis and Futuna",
  "welsh": "Wales",
  "yemeni": "Yemen",
  "zambian": "Zambia",
  "zimbabwean": "Zimbabwe",
  "\u00e5land island": "\u00c5land Islands",
  "united states": "USA",
  "alabama": "USA",
  "alaska": "USA",
  "arizona": "USA",
  "arkansas": "USA",
  "california": "USA",
  "colorado": "USA",
  "connecticut": "USA",
  "delaware": "USA",
  "florida": "USA",
  "georgia": "USA",
  "hawaii": "USA",
  "idaho": "USA",
  "illinois": "USA",
  "indiana": "USA",
  "iowa": "USA",
  "kansas": "USA",
  "kentucky": "USA",
  "louisiana": "USA",
  "maine": "USA",
  "maryland": "USA",
  "massachusetts": "USA",
  "michigan": "USA",
  "minnesota": "USA",
  "mississippi": "USA",
  "missouri": "USA",
  "montana": "USA",
  "nebraska": "USA",
  "nevada": "USA",
  "new hampshire": "USA",
  "new jersey": "USA",
  "new mexico": "USA",
  "new york": "USA",
  "north carolina": "USA",
  "north dakota": "USA",
  "ohio": "USA",
  "oklahoma": "USA",
  "oregon": "USA",
  "pennsylvania": "USA",
  "rhode island": "USA",
  "south carolina": "USA",
  "south dakota": "USA",
  "tennessee": "USA",
  "texas": "USA",
  "utah": "USA",
  "vermont": "USA",
  "virginia": "USA",
  "washington": "USA",
  "west virginia": "USA",
  "wisconsin": "USA",
  "wyoming": "USA",
};

export const manifest = {
  id: "stash_kbproductions", name: "KB Productions", version: "1.0.0",
  category: "adult", default_enabled: false,
  domains: [
    "2girls1camera.com", "*.2girls1camera.com", "ad4x.com", "*.ad4x.com", "allanal.com", "*.allanal.com",
    "alterotic.com", "*.alterotic.com", "amazingfilms.com", "*.amazingfilms.com", "analjesse.com", "*.analjesse.com",
    "analonly.com", "*.analonly.com", "baretwinks.com", "*.baretwinks.com", "beddableboys.com", "*.beddableboys.com",
    "bemefi.com", "*.bemefi.com", "benefitmonkey.com", "*.benefitmonkey.com", "bestbareback.com", "*.bestbareback.com",
    "biggulpgirls.com", "*.biggulpgirls.com", "bjraw.com", "*.bjraw.com", "blackbullchallenge.com", "*.blackbullchallenge.com",
    "blakemason.com", "*.blakemason.com", "boppingbabes.com", "*.boppingbabes.com", "cannonprod.com", "*.cannonprod.com",
    "collectivecorruption.com", "*.collectivecorruption.com", "comeinside.com", "*.comeinside.com", "cosplayxgirls.com", "*.cosplayxgirls.com",
    "cougarseason.com", "*.cougarseason.com", "creampiethais.com", "*.creampiethais.com", "darkshade.com", "*.darkshade.com",
    "deepthroatsirens.com", "*.deepthroatsirens.com", "dickhddaily.com", "*.dickhddaily.com", "diredesires.com", "*.diredesires.com",
    "dirtyauditions.com", "*.dirtyauditions.com", "divine-dd.com", "*.divine-dd.com", "doggvision.com", "*.doggvision.com",
    "downblousejerk.com", "*.downblousejerk.com", "dripdropprod.net", "*.dripdropprod.net", "edwardjames.com", "*.edwardjames.com",
    "emonetwork.com", "*.emonetwork.com", "facialsforever.com", "*.facialsforever.com", "fantasypov.com", "*.fantasypov.com",
    "freakmobhardcore.com", "*.freakmobhardcore.com", "freakmobmedia.com", "*.freakmobmedia.com", "gaylifenetwork.com", "*.gaylifenetwork.com",
    "gogobarauditions.com", "*.gogobarauditions.com", "gogoworldporn.com", "*.gogoworldporn.com", "gotfilled.com", "*.gotfilled.com",
    "hardwerk.com", "*.hardwerk.com", "hobybuchanon.com", "*.hobybuchanon.com", "inkedpov.com", "*.inkedpov.com",
    "inmelanin.com", "*.inmelanin.com", "inserted.com", "*.inserted.com", "jamie-young.com", "*.jamie-young.com",
    "jav888.com", "*.jav888.com", "javhub.com", "*.javhub.com", "jizzaddiction.com", "*.jizzaddiction.com",
    "joeschmoevideos.com", "*.joeschmoevideos.com", "johnnyrapid.com", "*.johnnyrapid.com", "labelladx.com", "*.labelladx.com",
    "lady-sonia.com", "*.lady-sonia.com", "legendaryx.com", "*.legendaryx.com", "lezkey.com", "*.lezkey.com",
    "lildsplayhouse.com", "*.lildsplayhouse.com", "lingerietales.com", "*.lingerietales.com", "lucidflix.com", "*.lucidflix.com",
    "lukecooperx.com", "*.lukecooperx.com", "machofactory.com", "*.machofactory.com", "madbrosx.com", "*.madbrosx.com",
    "mariskax.com", "*.mariskax.com", "meanfeetfetish.com", "*.meanfeetfetish.com", "milflicious.com", "*.milflicious.com",
    "nastydaddy.com", "*.nastydaddy.com", "nickmarxx.com", "*.nickmarxx.com", "nikkizee.com", "*.nikkizee.com",
    "nylonperv.com", "*.nylonperv.com", "nympho.com", "*.nympho.com", "nyseedxxx.com", "*.nyseedxxx.com",
    "pascalssubsluts.com", "*.pascalssubsluts.com", "passionpov.com", "*.passionpov.com", "pervect.com", "*.pervect.com",
    "poundedpetite.com", "*.poundedpetite.com", "povperv.com", "*.povperv.com", "purgatoryx.com", "*.purgatoryx.com",
    "queercrush.com", "*.queercrush.com", "realbikinigirls.com", "*.realbikinigirls.com", "red-xxx.com", "*.red-xxx.com",
    "rickysroom.com", "*.rickysroom.com", "s3xus.com", "*.s3xus.com", "seska.com", "*.seska.com",
    "severesexfilms.com", "*.severesexfilms.com", "sextapes.com", "*.sextapes.com", "sexymodernbull.com", "*.sexymodernbull.com",
    "shehergirls.com", "*.shehergirls.com", "shesbrandnew.com", "*.shesbrandnew.com", "sidechick.com", "*.sidechick.com",
    "swallowed.com", "*.swallowed.com", "teachtwinks.com", "*.teachtwinks.com", "theartemixxx.com", "*.theartemixxx.com",
    "topwebmodels.com", "*.topwebmodels.com", "toughlovex.com", "*.toughlovex.com", "trashyneverclassy.com", "*.trashyneverclassy.com",
    "trueanal.com", "*.trueanal.com", "twinklight.tv", "*.twinklight.tv", "twinkylicious.com", "*.twinkylicious.com",
    "upskirtjerk.com", "*.upskirtjerk.com", "vrhush.com", "*.vrhush.com", "wankitnow.com", "*.wankitnow.com",
    "xful.com", "*.xful.com", "xxxtryout.com", "*.xxxtryout.com", "yesgirlz.com", "*.yesgirlz.com",
    "yummycouple.com", "*.yummycouple.com", "z-filmz-originals.com", "*.z-filmz-originals.com",
  ],
  capabilities: { media: ["url"], performer: ["url"] },
};

function netloc(url) {
  const match = /^[A-Za-z][A-Za-z0-9+.-]*:\/\/([^/?#]+)/.exec(String(url));
  return match ? match[1] : "";
}

function url_fragment(url) {
  const index = String(url).indexOf("#");
  return index >= 0 ? String(url).slice(index + 1) : "";
}

function clean_url(url) { return String(url).replace(/\?.*$/, ""); }

function tour_url(url) {
  const pattern = new RegExp("^(https?://)(?:www\\.)?(" + TOUR_DOMAIN.join("|") + ")\\.");
  return String(url).replace(pattern, "$1tour.$2.");
}

function fix_url(url) {
  return tour_url(String(url).replace(/suckthisdick\.com/g, "hobybuchanon.com").replace(/api\.nyseedxxx\.com/g, "nyseedxxx.com"));
}

function site_url(site, page_url) {
  return NO_SITE_OF_THEIR_OWN.has(site) ? `https://${netloc(page_url)}` : `https://${site}`;
}

function make_performer_url(slug, site, page_url) {
  const path = site === "jamie-young.com" ? "girls" : site === "pascalssubsluts.com" ? "sluts" : "models";
  return `${site_url(site, page_url)}/${path}/${slug}`;
}

function studio_name(site) { return STUDIO_MAP[site] || site; }

function scene_date(value) {
  if (!value) return null;
  const text = String(value).slice(0, 10).replace(/\//g, "-");
  return /^\d{4}-\d{2}-\d{2}$/.test(text) ? text : null;
}

function strip_tags(value) { return clean(String(value == null ? "" : value)); }

function to_seconds(value) {
  const parts = String(value == null ? "" : value).trim().split(":");
  if (parts.length > 3 || !parts.every(part => /^\d+(\.\d+)?$/.test(part))) return null;
  let total = 0;
  for (let index = 0; index < parts.length; index++) total += parseFloat(parts[index]) * Math.pow(60, parts.length - 1 - index);
  return Math.round(total) || null;
}

function get_code(raw) {
  const sceneCode = raw && raw.scene_code;
  if (sceneCode) {
    const match = /^([^_]*\d[^_]*)/.exec(String(sceneCode));
    if (match) return match[1];
  }
  const trailer = raw && raw.trailer_url;
  if (trailer) {
    const last = String(trailer).split("/").pop();
    const match = /^(\w{2,3}\d{4})/.exec(last);
    if (match) return match[1];
  }
  if (raw && raw.id != null) return String(raw.id);
  return null;
}

function cast_from_models(models) {
  if (!Array.isArray(models)) return [];
  return models
    .filter(model => model && model.name)
    .map((model, order) => ({
      id: null,
      name: clean(model.name),
      character: null,
      order,
      profile_path: model.thumb ? clean(String(model.thumb).replace(/^\/\//, "https://")) : null,
    }));
}

function cast_from_performers(performers) {
  if (!Array.isArray(performers)) return [];
  return performers
    .filter(performer => performer && performer.name)
    .map((performer, order) => ({
      id: null,
      name: clean(performer.name),
      character: null,
      order,
      profile_path: performer.avatar ? clean(String(performer.avatar).replace(/^\/\//, "https://")) : null,
    }));
}

function company(name) { return { id: null, name: clean(name), logo_path: null, origin_country: null }; }

function cover_image(raw) {
  const extra = Array.isArray(raw.extra_thumbnails) ? raw.extra_thumbnails[0] : null;
  const special = Array.isArray(raw.special_thumbnails) ? raw.special_thumbnails[0] : null;
  const candidates = [raw.trailer, raw.poster_url, raw.trailer_screencap, extra, raw.thumb, special].filter(Boolean);
  const cover = candidates.find(candidate => typeof candidate === "string" && DEFAULT_IMAGE_EXT.test(candidate));
  return cover ? clean(cover).replace(/^\/\//, "https://") : null;
}

async function fetch_page_props(ctx, url) {
  const text = await http(ctx, url);
  const match = /<script id="__NEXT_DATA__" type="application\/json">([\s\S]+?)<\/script>/.exec(text);
  if (!match) throw new Error("页面缺少 __NEXT_DATA__ JSON");
  let parsed;
  try { parsed = JSON.parse(match[1]); } catch { throw new Error("__NEXT_DATA__ 不是有效 JSON"); }
  const props = parsed && parsed.props && parsed.props.pageProps;
  if (!props) throw new Error("页面 JSON 缺少 props.pageProps");
  return props;
}

function content_scene(raw, page_url) {
  const site = raw.site_domain;
  if (!site) throw new Error("页面 JSON 缺少 site_domain");
  const title = String(raw.title || "").trim();
  if (!title) throw new Error("页面缺少影片标题");
  const tags = Array.isArray(raw.tags) ? raw.tags.slice() : [];
  if (site === "vrhush.com" && tags.indexOf("Virtual Reality") === -1) tags.push("Virtual Reality");
  let name = studio_name(site);
  if (site === "purgatoryx.com") {
    const series = tags.find(tag => tag === "Heaven" || tag === "Hell");
    if (series) name = series;
  }
  const extra = {
    media_type: "video",
    overview: strip_tags(raw.description) || null,
    release_date: scene_date(raw.publish_date),
    runtime: to_seconds(raw.seconds_duration) || to_seconds(raw.videos_duration),
    poster_path: cover_image(raw),
    genres: tags.filter(tag => typeof tag === "string" && tag).map(tag => ({ id: null, name: clean(tag) })),
    production_companies: [company(name)],
    credits: { cast: cast_from_models(raw.models_thumbs), crew: [] },
  };
  return item(page_url, title, page_url, extra);
}

function video_scene(raw, page_url) {
  const thumbnail = raw.thumbnail && raw.thumbnail.url ? raw.thumbnail.url : null;
  const site = thumbnail ? netloc(thumbnail) : netloc(page_url);
  const title = String(raw.title || "").trim();
  if (!title) throw new Error("页面缺少影片标题");
  const tags = Array.isArray(raw.categories) ? raw.categories : [];
  const extra = {
    media_type: "video",
    overview: strip_tags(raw.description) || null,
    release_date: scene_date(raw.createdAt),
    runtime: to_seconds(raw.duration),
    poster_path: thumbnail ? clean(thumbnail).replace(/^\/\//, "https://") : null,
    genres: tags.filter(tag => tag && tag.name).map(tag => ({ id: null, name: clean(tag.name) })),
    production_companies: [company(studio_name(site))],
    credits: { cast: cast_from_performers(raw.performers), crew: [] },
  };
  return item(page_url, title, page_url, extra);
}

async function scrape_scene(ctx, url) {
  const props = await fetch_page_props(ctx, url);
  let scene = null;
  if (props.content) {
    let content = props.content;
    const fragment = url_fragment(url);
    if (fragment && fragment !== String(content.id)) {
      const related = Array.isArray(content.related_scenes) ? content.related_scenes : [];
      content = related.find(candidate => String(candidate.id) === fragment) || null;
      if (!content) throw new Error(`页面没有 id 为 ${fragment} 的相关场景`);
    }
    scene = content_scene(content, url);
  }
  if (props.video) scene = video_scene(props.video, url);
  if (!scene) throw new Error("页面 JSON 没有可识别的场景数据");
  return scene;
}

function sanitize_gender(value) {
  if (!value) return null;
  const gender = String(value).trim().toLowerCase().replace(/[\s-]+/g, "_");
  return GENDERS.has(gender) ? gender : null;
}

function feetinches_to_cm(feet, inches) { return Math.round((Number(feet) * 12 + Number(inches)) * 2.54); }

function lbs_to_kg(lbs) { return Math.round(Number(lbs) / 2.2046); }

function height_cm(value) {
  const height = clean(value == null ? "" : value);
  let match;
  if ((match = /^(\d+)\s*cm/.exec(height))) return Number(match[1]);
  if ((match = /(\d+)\D+(\d+).+/.exec(height))) return feetinches_to_cm(match[1], match[2]);
  if ((match = /^(\d+)'$/.exec(height))) return feetinches_to_cm(match[1], 0);
  if ((match = /^(\d\.\d\d)$/.exec(height))) return Math.round(parseFloat(match[1]) * 100);
  if (/^\d+$/.test(height)) return Number(height);
  return null;
}

function weight_kg(value, site) {
  const weight = value == null ? "" : String(value);
  let match;
  if ((match = /(\d+)\slbs?/.exec(weight))) return lbs_to_kg(match[1]);
  if ((match = /(\d+)\skg/.exec(weight))) return Number(match[1]);
  if ((match = /^([\d.]+)$/.exec(weight))) return STUDIO_USES_IMPERIAL.has(site) ? lbs_to_kg(match[1]) : Math.round(parseFloat(match[1]));
  return null;
}

function guess_nationality(country) {
  const parts = String(country).split(",");
  for (let index = 0; index < parts.length; index++) {
    const part = parts[index].trim().toLowerCase();
    if (index && US_STATE_CODES.has(part)) return "USA";
    if (Object.prototype.hasOwnProperty.call(DEMONYMS, part)) return DEMONYMS[part];
  }
  return country;
}

function performer_details(raw, page_url) {
  const lower = {};
  for (const key in raw) lower[key.toLowerCase()] = raw[key];
  const fields = Array.isArray(raw.fields) ? raw.fields : [];
  for (const entry of fields) {
    if (Array.isArray(entry) && entry.length === 2) lower[String(entry[0]).toLowerCase()] = entry[1];
  }
  const name = lower.name;
  if (!name) throw new Error("页面 JSON 缺少模特姓名");
  const site = lower.site_domain || netloc(page_url);

  const result = { id: page_url, name: clean(name), urls: [] };
  if (lower.slug) result.urls.push(make_performer_url(lower.slug, site, page_url));

  const gender = sanitize_gender(lower.gender);
  if (gender) result.gender = gender;

  const image = lower.thumb || lower.thumbnail;
  if (image) result.image = clean(String(image).replace(/^\/\//, "https://"));

  const overview = strip_tags(lower.bio || lower.details || "");
  if (overview) result.overview = overview;

  const birthdate = lower.birthdate;
  if (birthdate && birthdate !== "1969-12-31" && /^\d{4}-\d{2}-\d{2}$/.test(String(birthdate))) result.birth_date = String(birthdate);

  if (lower.measurements) result.measurements = clean(String(lower.measurements).replace(/\|/g, "-"));

  if (lower.eyes) result.eye_color = clean(lower.eyes);

  const ethnicity = lower.ethnicity || lower.race;
  if (ethnicity) result.ethnicity = clean(ethnicity);

  const height = height_cm(lower.height);
  if (height != null) result.height = height;

  const weight = weight_kg(lower.weight, site);
  if (weight != null) result.weight = weight;

  if (lower.hair) result.hair_color = clean(lower.hair);

  if (lower.born) result.country = guess_nationality(lower.born);

  const twitter = String(lower.twitter || "").replace(/^@/, "");
  if (twitter) result.urls.push(`https://twitter.com/${twitter}`);
  const instagram = String(lower.instagram || "").replace(/^@/, "");
  if (instagram) result.urls.push(`https://www.instagram.com/${instagram}`);

  return result;
}

async function scrape_performer(ctx, url) {
  const props = await fetch_page_props(ctx, url);
  let raw = props.model;
  if (!raw) {
    const girl = props.girl;
    raw = girl && Array.isArray(girl.data) ? girl.data[0] : girl;
  }
  if (!raw) throw new Error("页面 JSON 没有模特数据");
  return performer_details(raw, url);
}

export async function url(ctx) {
  const source = String(ctx.url || "");
  if (!netloc(source)) throw new Error("不是受支持的影片链接");
  return fix_result_urls(await scrape_scene(ctx, tour_url(clean_url(source))));
}

export async function performer_url(ctx) {
  const source = String(ctx.url || "");
  if (!netloc(source)) throw new Error("不是受支持的模特链接");
  return fix_result_urls(await scrape_performer(ctx, tour_url(clean_url(source))));
}

// Upstream runs `replace_all(result, "url", fix_url)` at the very end; the only
// URL the models expose is the homepage, which is the page URL we already
// cleaned, so this is a no-op guard for the two redirecting legacy hosts.
function fix_result_urls(result) {
  if (result && result.homepage) result.homepage = fix_url(result.homepage);
  if (result && Array.isArray(result.urls)) result.urls = result.urls.map(fix_url);
  return result;
}
