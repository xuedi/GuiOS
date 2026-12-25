"""Put only the icons that src/gui/src/icons.rs lists into a font. Called by icons.sh."""

import json
import re
import sys

from fontTools import subset, ttLib

FOLDER = "build/lucide/unpacked/package/font/"

# Lines look like: pub const WEB: Icon = '\u{e0e8}'; // globe
source = open("src/gui/src/icons.rs").read()
icons = re.findall(r"^pub const .*\\u\{(\w+)\}.*; // (\S+)", source, re.MULTILINE)

# A new version of Lucide must not turn an icon into another one
numbers = json.load(open(FOLDER + "codepoints.json"))
for number, name in icons:
    if numbers.get(name) != int(number, 16):
        sys.exit(f"the icon {name} does not have the number {number}")

# The table GSUB turns typed names into icons; it is broken for the tool and not needed
font = ttLib.TTFont(FOLDER + "lucide.ttf", recalcTimestamp=False)
del font["GSUB"]
subsetter = subset.Subsetter(subset.Options(glyph_names=False))
subsetter.populate(unicodes=[int(number, 16) for number, _ in icons])
subsetter.subset(font)
font.save("src/gui/assets/lucide-icons.ttf")
