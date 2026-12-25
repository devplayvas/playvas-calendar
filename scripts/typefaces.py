#!/usr/bin/env python3
"""Makes the table of the free typefaces that can be chosen, and the font that shows the name of each of them.
Every file is fixed to one commit of the repository of its makers, and has its size and SHA-256 in the table.

    scripts/typefaces.py <folder for the downloaded files>

Writes crates/core/src/typeface_table.rs, assets/fonts/Names.ttc and assets/fonts/NAMES.txt.
"""
import concurrent.futures, hashlib, io, pathlib, sys, urllib.parse, urllib.request
from fontTools import subset
from fontTools.ttLib import TTCollection, TTFont

GOOGLE = "google/fonts/ba5b6e57f9ba58c967fbe54dafb5eaa12fcc77c9/ofl/"
SUIT = "sun-typeface/SUIT/55118d981336d8fce005eb62888c12c0568ef7b0/fonts/static/ttf/SUIT-"
SUITE = "sun-typeface/SUITE/a114fec078bfcbdc93a7b2190510ab83de2a2d40/fonts/static/ttf/SUITE-"
WANTED = "wanteddev/wanted-sans/02c9b822349c188ada95f9e2d90c2ed18f853235/packages/wanted-sans/fonts/ttf/WantedSans-"
SPOQA = "spoqa/spoqa-han-sans/6473330babd9f8e486114f1d9a7e7166e2028c51/Subset/SpoqaHanSansNeo/SpoqaHanSansNeo-"
NOTO = "notofonts/noto-cjk/f8d157532fbfaeda587e826d4cd5b21a49186f7c/"
ASTA = "42dot/Asta-Sans/69ecccd58dcb8b506f665867733b17773bc4bb9f/fonts/ttf/AstaSans-"
HAHMLET = "hyper-type/hahmlet/f9c5dac25d88015e9f0953253cec1a71854b7d24/fonts/ttf/Hahmlet-"
GALMURI = "quiple/galmuri/71e1cacf1437a11220307120e63e30bc275312d4/dist/Galmuri11"
D2 = "naver/d2-coding-font/48d294137e3b65158deef2f5846d2e335e43f92f/fonts/ttf/D2Coding-"
def pair(at, kind=".ttf"): return [at + "Regular" + kind, at + "Bold" + kind]
def g(folder, name, *weights): return [f"{GOOGLE}{folder}/{name}{w}.ttf" for w in weights or ("-Regular",)]
BOTH = ("-Regular", "-Bold")
# Kind, Korean name, name of its makers, files: regular first, then bold where there is one. Every file has one weight, as text controls know no others
FACES = [
    ("Sans", "나눔고딕", "Nanum Gothic", g("nanumgothic", "NanumGothic", *BOTH)),
    ("Sans", "본고딕", "Noto Sans KR", pair(NOTO + "Sans/SubsetOTF/KR/NotoSansKR-", ".otf")),
    ("Sans", "스포카 한 산스 네오", "Spoqa Han Sans Neo", pair(SPOQA)),
    ("Sans", "수트", "SUIT", pair(SUIT)),
    ("Sans", "수이트", "SUITE", pair(SUITE)),
    ("Sans", "원티드 산스", "Wanted Sans", pair(WANTED)),
    ("Sans", "IBM 플렉스 산스", "IBM Plex Sans KR", g("ibmplexsanskr", "IBMPlexSansKR", *BOTH)),
    ("Sans", "고운돋움", "Gowun Dodum", g("gowundodum", "GowunDodum")),
    ("Sans", "고딕 A1", "Gothic A1", g("gothica1", "GothicA1", *BOTH)),
    ("Sans", "아스타 산스", "Asta Sans", pair(ASTA)),
    ("Sans", "해바라기", "Sunflower", g("sunflower", "Sunflower", "-Medium", "-Bold")),
    ("Sans", "오빗", "Orbit", g("orbit", "Orbit")),
    ("Sans", "굴림", "Gulim", g("gulim", "Gulim")),
    ("Sans", "돋움", "Dotum", g("dotum", "Dotum")),
    ("Serif", "나눔명조", "Nanum Myeongjo", g("nanummyeongjo", "NanumMyeongjo", *BOTH)),
    ("Serif", "본명조", "Noto Serif KR", pair(NOTO + "Serif/SubsetOTF/KR/NotoSerifKR-", ".otf")),
    ("Serif", "고운바탕", "Gowun Batang", g("gowunbatang", "GowunBatang", *BOTH)),
    ("Serif", "함렡", "Hahmlet", pair(HAHMLET)),
    ("Serif", "송명", "Song Myung", g("songmyung", "SongMyung")),
    ("Serif", "디필레이아", "Diphylleia", g("diphylleia", "Diphylleia")),
    ("Serif", "그랜디플로라", "Grandiflora One", g("grandifloraone", "GrandifloraOne")),
    ("Serif", "바탕", "Batang", g("batang", "Batang")),
    ("Serif", "궁서", "Gungsuh", g("gungsuh", "Gungsuh")),
    ("Hand", "나눔손글씨 펜", "Nanum Pen Script", g("nanumpenscript", "NanumPenScript")),
    ("Hand", "나눔손글씨 붓", "Nanum Brush Script", g("nanumbrushscript", "NanumBrushScript")),
    ("Hand", "개구쟁이", "Gaegu", g("gaegu", "Gaegu", *BOTH)),
    ("Hand", "감자꽃마을", "Gamja Flower", g("gamjaflower", "GamjaFlower")),
    ("Hand", "하이멜로디", "Hi Melody", g("himelody", "HiMelody")),
    ("Hand", "서툰이야기", "Poor Story", g("poorstory", "PoorStory")),
    ("Hand", "싱글데이", "Single Day", g("singleday", "SingleDay")),
    ("Hand", "독도", "Dokdo", g("dokdo", "Dokdo")),
    ("Hand", "동해독도", "East Sea Dokdo", g("eastseadokdo", "EastSeaDokdo")),
    ("Title", "주아", "Jua", g("jua", "Jua")),
    ("Title", "도현", "Do Hyeon", g("dohyeon", "DoHyeon")),
    ("Title", "검은고딕", "Black Han Sans", g("blackhansans", "BlackHanSans")),
    ("Title", "동글", "Dongle", g("dongle", "Dongle", *BOTH)),
    ("Title", "연성", "Yeon Sung", g("yeonsung", "YeonSung")),
    ("Title", "기랑해랑", "Kirang Haerang", g("kiranghaerang", "KirangHaerang")),
    ("Title", "구기", "Gugi", g("gugi", "Gugi")),
    ("Title", "스타일리시", "Stylish", g("stylish", "Stylish")),
    ("Title", "귀여운 폰트", "Cute Font", g("cutefont", "CuteFont")),
    ("Title", "베이글 팻", "Bagel Fat One", g("bagelfatone", "BagelFatOne")),
    ("Title", "가석", "Gasoek One", g("gasoekone", "GasoekOne")),
    ("Title", "모이라이", "Moirai One", g("moiraione", "MoiraiOne")),
    ("Title", "흑백사진", "Black And White Picture", g("blackandwhitepicture", "BlackAndWhitePicture")),
    ("Fixed", "나눔고딕코딩", "Nanum Gothic Coding", g("nanumgothiccoding", "NanumGothicCoding", *BOTH)),
    ("Fixed", "D2코딩", "D2Coding", pair(D2)),
    ("Fixed", "갈무리", "Galmuri", [GALMURI + ".ttf", GALMURI + "-Bold.ttf"]),
    ("Fixed", "굴림체", "GulimChe", g("gulimche", "GulimChe")),
    ("Fixed", "돋움체", "DotumChe", g("dotumche", "DotumChe")),
    ("Fixed", "바탕체", "BatangChe", g("batangche", "BatangChe")),
    ("Fixed", "궁서체", "GungsuhChe", g("gungsuhche", "GungsuhChe")),
]

def fetch(folder, at):
    file = folder / at.replace("/", "__")
    if not file.exists():
        request = urllib.request.Request("https://raw.githubusercontent.com/" + urllib.parse.quote(at), headers={"User-Agent": "typeface-table"})
        file.write_bytes(urllib.request.urlopen(request, timeout=60).read())
    return file.read_bytes()

def named(data, korean, n):
    """The letters of its own name only. The licence reserves the name of many of them, so it gets another one."""
    font = TTFont(io.BytesIO(data))
    o = subset.Options(); o.name_IDs = [0, 13, 14]; o.layout_features = []; o.hinting = False; o.notdef_outline = True; o.drop_tables += ["GSUB", "GPOS", "GDEF", "BASE", "vhea", "vmtx", "VORG", "DSIG", "STAT", "HVAR", "MVAR", "meta", "gasp"]
    s = subset.Subsetter(o); s.populate(text=korean); s.subset(font)
    missing = set(korean) - {" "} - {chr(c) for c in font.getBestCmap()}
    if missing: raise SystemExit(f"{korean} has no {missing}")
    names = font["name"]
    kept = {i: str(r) for i in (0, 13, 14) if (r := names.getDebugName(i))}
    names.names = []
    name = f"Playvas Name {n}"
    for i, v in {**kept, 1: name, 2: "Regular", 3: name, 4: name, 5: "Version 1.0", 6: name.replace(" ", "")}.items(): names.setName(v, i, 3, 1, 0x409)
    font["OS/2"].usWeightClass = 400; font["OS/2"].fsSelection = 0x40; font["head"].macStyle = 0
    out = io.BytesIO(); font.save(out)
    return TTFont(io.BytesIO(out.getvalue())), kept.get(0, "")

folder = pathlib.Path(sys.argv[1]); folder.mkdir(parents=True, exist_ok=True)
root = pathlib.Path(__file__).resolve().parent.parent
with concurrent.futures.ThreadPoolExecutor(8) as pool: data = dict(zip(all_ := [f for *_, files in FACES for f in files], pool.map(lambda f: fetch(folder, f), all_)))
table = ['//! Free typefaces with Korean letters, all under the SIL Open Font License 1.1. Made by `scripts/typefaces.py`.', "use crate::typeface::{File, Kind::*, Typeface};", "", "#[rustfmt::skip]", f"pub const TYPEFACES: [Typeface; {len(FACES)}] = ["]
collection, notes = TTCollection(), []
for n, (kind, korean, name, files) in enumerate(FACES):
    listed = ", ".join(f'File {{ at: "{f}", size: {len(data[f])}, sha256: "{hashlib.sha256(data[f]).hexdigest()}" }}' for f in files)
    table.append(f'    Typeface {{ kind: {kind}, name: "{korean}", latin: "{name}", files: &[{listed}] }},')
    font, right = named(data[files[0]], korean, n)
    collection.fonts.append(font)
    notes.append(f"{name}: {' '.join(right.split())}")
table.append("];")
(root / "crates/core/src/typeface_table.rs").write_text("\n".join(table) + "\n")
collection.save(root / "assets/fonts/Names.ttc")
(root / "assets/fonts/NAMES.txt").write_text("Names.ttc holds the letters of the names of these typefaces, taken from them and stored under other names.\nAll of them are licensed under the SIL Open Font License 1.1 (OFL.txt).\n\n" + "\n".join(notes) + "\n")
