#!/usr/bin/env python3
"""Writes crates/core/src/lunar_table.rs: Korean lunar years and the 24 solar terms.

Everything is computed from the JPL ephemeris DE440 for UTC+9:
  python3 -m pip install skyfield
  python3 scripts/tables.py <path of de440s.bsp> > crates/core/src/lunar_table.rs
de440s.bsp: https://ssd.jpl.nasa.gov/ftp/eph/planets/bsp/
"""
import bisect, datetime, math, sys
import numpy as np
from skyfield import almanac
from skyfield.api import load, load_file
from skyfield.framelib import ecliptic_frame
from skyfield.searchlib import find_discrete

LUNAR = range(1912, 2051)
TERMS = range(1962, 2051)
EPOCH = datetime.date(1970, 1, 1)
number = lambda *ymd: (datetime.date(*ymd) - EPOCH).days
date = lambda n: EPOCH + datetime.timedelta(int(n))

sky = load_file(sys.argv[1])
clock = load.timescale()
earth, sun = sky["earth"], sky["sun"]


def sector(t):
    longitude = earth.at(t).observe(sun).apparent().frame_latlon(ecliptic_frame)[1].degrees
    return np.floor(longitude / 15).astype(int) % 24


sector.step_days = 5
span = clock.utc(LUNAR[0] - 2, 11, 1), clock.utc(LUNAR[-1] + 2, 2, 1)
korean = lambda t: math.floor(t.tt - t.delta_t / 86400 - 2440587.5 + 9 / 24)
terms = [(korean(t), int(k)) for t, k in zip(*find_discrete(*span, sector))]
moons = [korean(t) for t, k in zip(*find_discrete(*span, almanac.moon_phases(sky))) if k == 0]
major = [d for d, k in terms if k % 2 == 0]

# The month with the winter solstice is the 11th. Of 13 months between two of them, the first without a major term is a leap month.
months = []  # (first day, length, month, leap)
winters = [bisect.bisect_right(moons, d) - 1 for d, k in terms if k == 18]
for a, b in zip(winters, winters[1:]):
    leap = next((i for i in range(a + 1, b) if not any(moons[i] <= d < moons[i + 1] for d in major)), None) if b - a == 13 else None
    month = 11
    for i in range(a, b):
        if i != a and i != leap:
            month = month % 12 + 1
        months.append((moons[i], moons[i + 1] - moons[i], month, i == leap))

print("//! Written by scripts/tables.py. Do not edit.")
print(f"pub const LUNAR_FROM: i32 = {LUNAR[0]};")
print("/// One lunar year each. Bits 0 to 12: months with 30 days, in order. Bits 13 to 16: month that is followed by its leap month, or 0.")
print("/// Bits 17 to 22: first day of the lunar year, in days after January 1.")
print(f"pub const LUNAR: [u32; {len(LUNAR)}] = [")
for y in LUNAR:
    i = next(i for i, m in enumerate(months) if m[2:] == (1, False) and date(m[0]).year == y)
    year = [months[i]]
    while months[i + 1][2:] != (1, False):
        i += 1
        year.append(months[i])
    leap = next((m[2] for m in year if m[3]), 0)
    bits = sum(1 << k for k, m in enumerate(year) if m[1] == 30)
    print(f"    {bits | leap << 13 | year[0][0] - number(y, 1, 1) << 17:#08x},")
print("];")

days = {y: [d for d, _ in terms if date(d).year == y] for y in TERMS}
place = lambda d: (date(d).month, date(d).day)
first = [min(place(days[y][k]) for y in TERMS) for k in range(24)]
print(f"pub const TERMS_FROM: i32 = {TERMS[0]};")
print("/// Earliest (month, day) of each solar term.")
print(f"pub const TERM_FIRST: [(u32, u32); 24] = {first};")
print("/// One year each, two bits per solar term: days after `TERM_FIRST`.")
print(f"pub const TERMS: [u64; {len(TERMS)}] = [")
for y in TERMS:
    assert len(days[y]) == 24
    late = [place(d)[1] - f[1] for d, f in zip(days[y], first)]
    assert all(0 <= n < 4 and place(d)[0] == f[0] for n, d, f in zip(late, days[y], first))
    print(f"    {sum(n << 2 * k for k, n in enumerate(late)):#014x},")
print("];")
