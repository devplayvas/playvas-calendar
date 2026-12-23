#!/usr/bin/env python3
"""Makes the two fonts for the name of the month: digits and one syllable of Noto Serif CJK KR and Pretendard Light.
The OFL reserves the original name of Pretendard, so changed versions get names of their own.

    scripts/fonts.py <NotoSerifCJK-Bold.ttc> <Pretendard-Light.otf>
"""
import sys
from fontTools import subset
from fontTools.ttLib import TTCollection, TTFont

def make(font, name, weight, to):
    o = subset.Options(); o.name_IDs = [0, 13, 14]; o.layout_features = ["kern"]; o.hinting = False; o.notdef_outline = True
    s = subset.Subsetter(o); s.populate(text="0123456789월"); s.subset(font)
    table = font["name"]
    kept = {i: str(r) for i in (0, 13, 14) if (r := table.getDebugName(i))}
    table.names = []
    for i, v in {**kept, 1: name, 2: "Regular", 3: name, 4: name, 5: "Version 1.0", 6: name.replace(" ", "")}.items(): table.setName(v, i, 3, 1, 0x409)
    font["OS/2"].usWeightClass = weight
    font["OS/2"].fsSelection = 0x40; font["head"].macStyle = 0
    if "CFF " in font:
        cff = font["CFF "].cff; cff.fontNames[0] = name.replace(" ", ""); top = cff.topDictIndex[0]
        top.FullName = top.FamilyName = name
    font.save(to)

serif, light = sys.argv[1:]
kr = next(f for f in TTCollection(serif).fonts if f["name"].getDebugName(1) == "Noto Serif CJK KR")
make(kr, "Playvas Month Serif", 400, "assets/fonts/MonthSerif.otf")
make(TTFont(light), "Playvas Month Light", 400, "assets/fonts/MonthLight.otf")
