"""Writes assets/city.map, the city of FriendShipping IO (build step 3).

    python scripts/make_city.py [--seed N] [--size CELLS]

A grid of streets with an avenue every few streets, a road round the edge, and
blocks between them: most of buildings, some parks with trees and ponds, some
parking lots, a few pairs of blocks joined into one, and 6 pickups (DF) and 6
drop-offs (RF) spread as far apart as they go. The same seed writes the same
file, so the file is never edited by hand: change this script and run it again.

The game draws each cell 64 pixels a side (`city::CELL`). The file's `cell 2 2`
is only the size `cargo sim assets` draws the map on its sheet.
"""

import argparse
import os
import random

ROAD = "."
START = "S"
GROUND = ","
PARK = '"'
TREE = "t"
WATER = "~"
LOT = "="
FAMILIES = "abcd"  # terracotta, sand, teal, lilac
WAREHOUSE = "W"
PICKUP = "p"
DROPOFF = "r"

# Each character: its kind, whether it is solid, and its color on the sheet.
KINDS = [
    (ROAD, "road", False, "r"),
    (GROUND, "ground", False, "g"),
    (PARK, "park", False, "p"),
    (TREE, "tree", False, "t"),
    (WATER, "water", True, "w"),
    (LOT, "lot", False, "l"),
    ("a", "terracotta", True, "1"),
    ("b", "sand", True, "2"),
    ("c", "teal", True, "3"),
    ("d", "lilac", True, "4"),
    (WAREHOUSE, "warehouse", True, "5"),
    (PICKUP, "pickup", False, "6"),
    (DROPOFF, "dropoff", False, "7"),
]

# Blocks are 4 to 7 cells wide and 3 to 5 tall; every fifth road is an avenue,
# two cells wide. A street is one cell, 64 pixels.
BLOCK_X = (4, 7)
BLOCK_Y = (3, 5)
AVENUE_EVERY = 5
SITES = 6
JOINED = 0.07
PARKS = 0.07
LOTS = 0.06
COURTYARD = 0.1
TREES = 0.4


def spans(rng, size, low, high):
    """The blocks along one side, as (start, width), with a road of one cell at
    each end and one or two between each pair of blocks."""
    blocks = []
    at = 1
    roads = 0
    while True:
        left = size - 1 - at
        if left <= high + 1:
            assert left >= low, (size, left)
            blocks.append((at, left))
            return blocks
        roads += 1
        road = 2 if roads % AVENUE_EVERY == 0 else 1
        width = min(rng.randint(low, high), left - road - low)
        if width < low:
            blocks.append((at, left))
            return blocks
        blocks.append((at, width))
        at += width + road


def pieces(rng, x, y, w, h):
    """A block of buildings cut into rectangles of 2 or 3 cells a side, or
    fewer where the block itself is narrower."""
    if w <= 3 and h <= 3:
        return [(x, y, w, h)]
    across = w > 3 and (h <= 3 or w >= h)
    side = w if across else h
    cut = rng.randint(2, side - 2)
    if across:
        return pieces(rng, x, y, cut, h) + pieces(rng, x + cut, y, w - cut, h)
    return pieces(rng, x, y, w, cut) + pieces(rng, x, y + cut, w, h - cut)


class City:
    def __init__(self, size):
        self.size = size
        self.grid = [[ROAD] * size for _ in range(size)]

    def fill(self, x, y, w, h, key):
        for row in range(y, y + h):
            for col in range(x, x + w):
                self.grid[row][col] = key

    def around(self, x, y, w, h):
        """The keys of the cells beside a rectangle, on its four sides."""
        keys = set()
        for col in range(x, x + w):
            for row in (y - 1, y + h):
                if 0 <= row < self.size:
                    keys.add(self.grid[row][col])
        for row in range(y, y + h):
            for col in (x - 1, x + w):
                if 0 <= col < self.size:
                    keys.add(self.grid[row][col])
        return keys


def buildings(rng, city, x, y, w, h):
    """Fills a block with buildings, no two of one family side by side, and a
    courtyard here and there."""
    for px, py, pw, ph in pieces(rng, x, y, w, h):
        city.fill(px, py, pw, ph, GROUND)
        if rng.random() < COURTYARD:
            continue
        free = [key for key in FAMILIES if key not in city.around(px, py, pw, ph)]
        if free:
            city.fill(px, py, pw, ph, rng.choice(free))


def park(rng, city, x, y, w, h):
    city.fill(x, y, w, h, PARK)
    if w >= 5 and h >= 4:
        pw, ph = min(4, max(2, w - 4)), min(2, max(1, h - 3))
        px = x + rng.randint(1, w - pw - 1)
        py = y + rng.randint(1, h - ph - 1)
        city.fill(px, py, pw, ph, WATER)
    for row in range(y, y + h):
        for col in range(x, x + w):
            if city.grid[row][col] == PARK and rng.random() < TREES:
                city.grid[row][col] = TREE


def lot(rng, city, x, y, w, h):
    """A parking lot on one side of the block, buildings on the other."""
    if w >= h:
        cut = rng.randint(2, w - 2)
        city.fill(x, y, cut, h, LOT)
        buildings(rng, city, x + cut, y, w - cut, h)
    else:
        cut = rng.randint(2, h - 2)
        city.fill(x, y, w, cut, LOT)
        buildings(rng, city, x, y + cut, w, h - cut)


def site(rng, city, x, y, w, h, yard_key):
    """A warehouse with a yard of two cells along one side, open to the road."""
    side = rng.choice("nsew")
    if side == "n":
        city.fill(x, y, w, 2, yard_key)
        city.fill(x, y + 2, w, h - 2, WAREHOUSE)
    elif side == "s":
        city.fill(x, y + h - 2, w, 2, yard_key)
        city.fill(x, y, w, h - 2, WAREHOUSE)
    elif side == "w":
        city.fill(x, y, 2, h, yard_key)
        city.fill(x + 2, y, w - 2, h, WAREHOUSE)
    else:
        city.fill(x + w - 2, y, 2, h, yard_key)
        city.fill(x, y, w - 2, h, WAREHOUSE)


def spread(blocks, count):
    """`count` of the blocks, each in turn the farthest from those already
    picked, from the one nearest the middle of the first two."""
    def middle(block):
        x, y, w, h = block
        return (x + w / 2, y + h / 2)

    def far(block, picked):
        mx, my = middle(block)
        return min((mx - px) ** 2 + (my - py) ** 2 for px, py in map(middle, picked))

    picked = [blocks[0]]
    while len(picked) < count:
        rest = [block for block in blocks if block not in picked]
        picked.append(max(rest, key=lambda block: far(block, picked)))
    return picked


def make(seed, size):
    rng = random.Random(seed)
    city = City(size)
    columns = spans(rng, size, *BLOCK_X)
    rows = spans(rng, size, *BLOCK_Y)

    # Blocks, by their place in the grid. A few pairs across a street join
    # into one block; never across an avenue or the road round the edge.
    blocks = {}
    for j, (y, h) in enumerate(rows):
        for i, (x, w) in enumerate(columns):
            blocks[(i, j)] = (x, y, w, h)
    joined = []
    for key in sorted(blocks):
        if key not in blocks or rng.random() >= JOINED:
            continue
        i, j = key
        x, y, w, h = blocks[key]
        east, south = (i + 1, j), (i, j + 1)
        if rng.random() < 0.5 and east in blocks:
            ex, _, ew, _ = blocks[east]
            if ex - (x + w) == 1:
                del blocks[east]
                blocks[key] = (x, y, ex + ew - x, h)
                joined.append(key)
        elif south in blocks:
            _, sy, _, sh = blocks[south]
            if sy - (y + h) == 1:
                del blocks[south]
                blocks[key] = (x, y, w, sy + sh - y)
                joined.append(key)

    # The sites: 6 pickups and 6 drop-offs on blocks large enough, far apart,
    # pickups and drop-offs in turn.
    large = [blocks[key] for key in sorted(blocks) if key not in joined]
    large = [b for b in large if b[2] >= 5 and b[3] >= 4]
    center = size / 2
    large.sort(key=lambda b: (b[0] + b[2] / 2 - center) ** 2 + (b[1] + b[3] / 2 - center) ** 2)
    sites = spread(large, SITES * 2)
    for number, block in enumerate(sites):
        site(rng, city, *block, PICKUP if number % 2 == 0 else DROPOFF)

    for key in sorted(blocks):
        block = blocks[key]
        if block in sites:
            continue
        roll = rng.random()
        if key in joined and roll < 0.5 or roll < PARKS:
            park(rng, city, *block)
        elif roll < PARKS + LOTS:
            lot(rng, city, *block)
        else:
            buildings(rng, city, *block)

    # The start: on the street nearest the middle, between two crossings,
    # facing east.
    streets = sorted((y + h for y, h in rows[:-1]), key=lambda edge: abs(edge - center))
    middles = sorted((x + w // 2 for x, w in columns), key=lambda col: abs(col - center))
    y, x = next((y, x) for y in streets for x in middles if city.grid[y][x] == ROAD)
    city.grid[y][x] = START
    return city, len(sites)


def text(city, seed):
    lines = [
        f"# city.map, written by scripts/make_city.py --seed {seed} --size {city.size}.",
        "# Do not edit it by hand: change the script and run it again.",
        "# The game draws each cell 64 pixels a side (city::CELL); `cell 2 2` is",
        "# only how large `cargo sim assets` draws the map on its sheet.",
        "",
    ]
    for _, name, solid, _ in KINDS:
        lines.append(f"kind {name}" + (" solid" if solid else ""))
    lines.append("")
    for _, name, _, color in KINDS:
        lines.append(f"ground {name} {color} flat edge 0 1")
    lines += ["", "map city", "cell 2 2"]
    for key, name, _, _ in KINDS:
        lines.append(f"legend {key} = {name}")
    lines.append(f"legend {START} = road + start")
    lines += ["".join(row) for row in city.grid]
    return "\n".join(lines) + "\n"


def main():
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--seed", type=int, default=1)
    parser.add_argument("--size", type=int, default=200)
    args = parser.parse_args()
    city, sites = make(args.seed, args.size)
    path = os.path.join(os.path.dirname(__file__), "..", "assets", "city.map")
    os.makedirs(os.path.dirname(path), exist_ok=True)
    with open(path, "w", encoding="utf-8", newline="\n") as file:
        file.write(text(city, args.seed))
    counts = {}
    for row in city.grid:
        for key in row:
            counts[key] = counts.get(key, 0) + 1
    names = {key: name for key, name, _, _ in KINDS}
    names[START] = "start"
    summary = ", ".join(f"{names[key]} {counts[key]}" for key in sorted(counts, key=lambda k: -counts[k]))
    print(f"assets/city.map: {args.size}x{args.size} cells, {sites} sites; {summary}")


if __name__ == "__main__":
    main()
