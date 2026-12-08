#!/usr/bin/env python3
# entwurf_1.py -- made the first draft of game 2's town as a plan (apps/gamecad/plans/entwurf_1.citymap), once, from the
# list below: the river, the ways, the squares, the blocks between the ways (each side moved in by its way's half
# width) and the parcels along the blocks' fronts (strips cut across the block, split in the middle), the reserved
# parcels, the green and the land, walls and points.  The plan is drawn on by hand in GameCAD from here on: the file is
# the truth, not this script (running it again would undo those edits).
#
#   python apps/gamecad/tools/entwurf_1.py OUT.citymap      then: gamecad --resave OUT.citymap plans/entwurf_1.citymap
#
# Metres, x east, y north (docs/GAMECAD.md).  The town (about 700 x 600 m with the castle hill) lies on the west bank
# of the river Kalme in a valley running north to south, like the test landscape of lib/geom (Landscape): the old
# town inside its walls around the market, the station quarter west of it, the castle on its hill east of the river;
# the estate Lindenhof in the north-west, the village Erlenried in the south-east.  Every name is invented.

import sys

items = []
next_id = [1]


def add(kind, **kw):
    kw['kind'] = kind
    kw['id'] = next_id[0]
    next_id[0] += 1
    items.append(kw)
    return kw['id']


def lerp(a, b, t):
    return (a[0] + (b[0] - a[0]) * t, a[1] + (b[1] - a[1]) * t)


def mid(a, b):
    return lerp(a, b, 0.5)


# ---------------------------------------------------------------- the river and the ways

RIVER = [(150, 1536, 28), (130, 1100, 28), (90, 700, 30), (55, 450, 32), (40, 250, 34), (30, 100, 34), (35, -50, 34),
         (60, -250, 36), (110, -500, 38), (200, -900, 40), (260, -1200, 40), (300, -1536, 40)]
river = add('river', name='Kalme', sub='river', at=[(x, y) for x, y, _ in RIVER], widths=[w for _, _, w in RIVER])


def street(name, pts, w, sw, cls='side', surface='cobble', open_=None):
    return add('street', name=name, sub=cls, width=w, sidewalk=sw, surface=surface, at=pts, open=open_)


def lane(name, pts, w=4.0, open_=None):
    return add('lane', name=name, width=w, surface='cobble', at=pts, open=open_)


def path(name, pts, kind, w=2.5, surface='gravel', open_=None):
    return add('path', name=name, sub=kind, width=w, surface=surface, at=pts, open=open_)


# the axis station - market - bridge - castle (the tram runs along it)
# (it ends at the Westwall's edge: its round end, 8 m wide, would reach into the corners of the blocks beyond)
bahnhofstr = street('Bahnhofstraße', [(-505, 40), (-424.5, 40)], 10.0, 3.0, 'main')
street('Hohe Straße', [(-420, 40), (-270, 40)], 9.0, 2.0, 'main')
brueckenstr = street('Brückenstraße', [(-190, 40), (-60, 40), (58, 40), (100, 45)], 9.0, 2.0, 'main')
street('Schloßstraße', [(100, 45), (170, 85), (240, 150), (300, 215), (350, 262), (385, 280)], 8.0, 1.5, 'main', surface='paving')
# the ring along the old walls
street('Westwall', [(-420, -170), (-420, 230)], 6.0, 1.5)
street('Ostwall', [(-60, -170), (-60, 230)], 6.0, 1.5)
street('Nordwall', [(-420, 230), (0, 230)], 6.0, 1.5)
street('Südwall', [(-420, -170), (0, -170)], 6.0, 1.5)
# the station quarter
street('Am Bahnhof', [(-500, -65), (-500, 150)], 6.0, 1.5)
street('Gartenstraße', [(-500, 150), (-420, 150)], 6.0, 1.5)
street('Lindenstraße', [(-500, -65), (-420, -65)], 6.0, 1.5)
# the lanes of the old town
lane('Webergasse', [(-345, -170), (-345, 230)], 4.0)
lane('Schmiedgasse', [(-125, -170), (-125, 230)], 4.0)
lane('Kirchgasse', [(-420, 150), (-60, 150)], 5.0)
lane('Hafnergasse', [(-420, -65), (-60, -65)], 4.0)
lane('Krämergasse', [(-268, 70), (-268, 150)], 4.0)
lane('Bäckergasse', [(-192, 70), (-192, 150)], 4.0)
lane('Salzgasse', [(-268, 10), (-268, -65)], 4.0)
lane('Färbergasse', [(-192, 10), (-192, -65)], 4.0)
lane('Küstergasse', [(-230, 150), (-230, 230)], 3.5)
lane('Mühlgasse', [(-230, -65), (-230, -170)], 3.5)
# the bank path, the fair meadow's path, the cemetery's path
path('Uferweg', [(0, 230), (0, -300)], 'bank', 3.0)
path('Festplatzweg', [(-150, -170), (-150, -300), (0, -300)], 'footpath', 3.0)
path('Friedhofsweg', [(-350, 230), (-350, 262)], 'footpath', 2.5, open_='end')
# the country roads
street('Landstraße nach Lindenhof', [(-420, 230), (-520, 300), (-700, 520), (-840, 670)], 6.0, 0.0, 'country', 'gravel')
street('Landstraße nach Erlenried', [(100, 45), (140, -150), (200, -400), (330, -650), (480, -800)], 6.0, 0.0, 'country', 'gravel')
street('Dorfstraße', [(480, -800), (760, -800)], 6.0, 1.0, surface='gravel', open_='end')
street('Talstraße', [(-60, 230), (-45, 600), (-15, 1000), (40, 1536)], 6.0, 0.0, 'country', 'gravel', open_='end')
# field and forest paths
path('Feldweg am Lindenhof', [(-900, 700), (-1000, 760), (-1200, 800)], 'field', 3.0, 'earth', open_='end')
path('Waldweg zum Schloßberg', [(385, 280), (520, 300), (700, 420), (900, 520)], 'forest', 3.0, 'earth', open_='end')
path('Feldweg nach Erlenried', [(760, -800), (900, -760), (1100, -820)], 'field', 3.0, 'earth', open_='both')

# the railway past the station
add('railway', name='Bahnlinie', tracks=2, width=10.0, at=[(-760, 1536), (-640, 800), (-620, 400), (-620, -300), (-660, -800), (-760, -1536)])

# the bridge
add('bridge', name='Alte Brücke', sub='stone', width=13.0, way=brueckenstr, water=river, at=[(6, 40), (58, 40)])

# ---------------------------------------------------------------- squares

market = add('square', name='Marktplatz', sub='market', surface='cobble', at=[(-270, 10), (-190, 10), (-190, 70), (-270, 70)])
add('square', name='Bahnhofsplatz', sub='station', surface='paving', at=[(-572, -5), (-505, -5), (-505, 85), (-572, 85)])
add('square', name='Schloßhof', sub='court', surface='gravel', at=[(360, 255), (420, 255), (420, 305), (360, 305)])
add('square', name='Dorfplatz', sub='square', surface='gravel', at=[(580, -796), (640, -796), (640, -746), (580, -746)])
add('square', name='Gutshof Lindenhof', sub='court', surface='gravel', at=[(-900, 640), (-840, 640), (-840, 700), (-900, 700)])
add('square', name='Kirchplatz', sub='church', surface='cobble', at=[(-228, 152.5), (-127, 152.5), (-127, 176), (-228, 176)])

# ---------------------------------------------------------------- blocks and parcels

# a small generator of widths: the same numbers every run
seed = [12345]


def rnd():
    seed[0] = (seed[0] * 1103515245 + 12345) % 2147483648
    return seed[0] / 2147483648.0


def cuts(length, lo, hi):
    """the parts of a front: widths between lo and hi summing to length"""
    out = []
    left = length
    while left > hi + lo:
        w = round(lo + (hi - lo) * rnd(), 1)
        out.append(w)
        left -= w
    if left > hi:
        out.append(round(left / 2, 2))
        out.append(round(left - round(left / 2, 2), 2))
    else:
        out.append(round(left, 2))
    return out


def rect(x0, y0, x1, y1):
    return [(x0, y0), (x1, y0), (x1, y1), (x0, y1)]


blocks = {}


def block(name, x0, y0, x1, y1):
    """a block between ways (the box of what the ways leave), drawn as derived: GC3 makes such blocks from the streets"""
    pts = rect(x0, y0, x1, y1)
    add('block', name=name, at=pts, derived=True)
    blocks[name] = pts


# uses along a front: 'market' (shops), 'main' (shops and houses), 'lane' (houses and workshops), 'quarter' (houses),
# 'farm' (yards and houses)
def use_of(where):
    r = rnd()
    if where == 'market':
        return 'shop'
    if where == 'main':
        return 'shop' if r < 0.55 else ('residential' if r < 0.9 else 'workshop')
    if where == 'lane':
        return 'residential' if r < 0.6 else ('workshop' if r < 0.85 else 'yard')
    if where == 'farm':
        return 'yard' if r < 0.6 else 'residential'
    return 'residential' if r < 0.85 else 'shop'


def look_of(where):
    """floors, construction, roof"""
    r = rnd()
    if where == 'market':
        return (3, 4), [('sandstone', 30), ('timber', 50), ('plaster', 20)], 'gable'
    if where == 'main':
        return (2, 3 if r < 0.6 else 4), [('timber', 60), ('plaster', 40)], 'gable' if r < 0.8 else 'half_hip'
    if where == 'lane':
        return (2, 2 if r < 0.4 else 3), [('timber', 80), ('plaster', 20)], 'gable'
    if where == 'quarter':
        return (2, 3), [('brick', 60), ('plaster', 40)] if r < 0.5 else [('plaster', 100)], 'mansard' if r < 0.5 else 'hip'
    return (1, 2), [('timber', 50), ('plaster', 50)], 'half_hip' if r < 0.5 else 'gable'


shop_names = ['Bäckerei Kranz', 'Kolonialwaren Seidel', 'Eisenwaren Lindner', 'Tuchhandlung Brandt', 'Apotheke am Markt', 'Metzgerei Vogt',
              'Hutmacher Engel', 'Buchhandlung Röder', 'Schuhmacher Haas', 'Uhren und Schmuck Pohl', 'Drogerie Wendt', 'Konditorei Lämmle']
named = [0]


def parcel(ring, where, front=None, use=None, name=''):
    u = use or use_of(where)
    floors, build, roof = look_of(where)
    if u == 'yard':
        floors = (1, 1)
    return add('parcel', name=name, sub=u, floors=floors, build=build, roof=roof, at=ring, where=where)


def strips(c0, c1, c2, c3, lo, hi, both=True):
    """the strips of a quad from its front c0->c1 to its back c3->c2: [(t0, t1)]"""
    length = ((c1[0] - c0[0]) ** 2 + (c1[1] - c0[1]) ** 2) ** 0.5
    ts = [0.0]
    acc = 0.0
    for w in cuts(length, lo, hi):
        acc += w
        ts.append(min(acc / length, 1.0))
    ts[-1] = 1.0
    return list(zip(ts[:-1], ts[1:]))


def fill_block(name, fronts, where_front, where_back, lo=7.0, hi=13.0, reserve=None, one_sided=False):
    """parcels along a block: fronts 'ns' (south and north edges) or 'we' (west and east edges); reserve: {(side, i):
    (kind, name, n)}: n strips from strip i of side 'f' (front) or 'b' (back) become one special building"""
    x0, y0 = blocks[name][0]
    x1, y1 = blocks[name][2]
    if fronts == 'ns':
        c0, c1, c2, c3 = (x0, y0), (x1, y0), (x1, y1), (x0, y1)      # front south, back north
    else:
        c0, c1, c2, c3 = (x1, y0), (x1, y1), (x0, y1), (x0, y0)      # front east, back west
    ss = strips(c0, c1, c2, c3, lo, hi)
    reserve = reserve or {}
    skip = set()
    for (side, i), (kind, sname, n) in reserve.items():
        a, b = ss[i][0], ss[i + n - 1][1]
        p0, p1 = lerp(c0, c1, a), lerp(c0, c1, b)
        q0, q1 = lerp(c3, c2, a), lerp(c3, c2, b)
        if one_sided:
            ring = [p0, p1, q1, q0]
        elif side == 'f':
            ring = [p0, p1, mid(p1, q1), mid(p0, q0)]
        else:
            ring = [mid(p0, q0), mid(p1, q1), q1, q0]
        add('special', name=sname, sub=kind, at=ring)
        for k in range(i, i + n):
            skip.add((side, k))
    for k, (a, b) in enumerate(ss):
        p0, p1 = lerp(c0, c1, a), lerp(c0, c1, b)
        q0, q1 = lerp(c3, c2, a), lerp(c3, c2, b)
        if one_sided:
            if ('f', k) not in skip:
                parcel([p0, p1, q1, q0], where_front)
            continue
        if ('f', k) not in skip:
            parcel([p0, p1, mid(p1, q1), mid(p0, q0)], where_front)
        if ('b', k) not in skip:
            parcel([mid(p0, q0), mid(p1, q1), q1, q0], where_back)


# The old town: columns between Westwall -420 (half 4.5), Webergasse -345 (2), the market -270 / its lanes (edge
# -270), -190 (edge -190), Schmiedgasse -125 (2), Ostwall -60 (4.5); rows between Südwall -170 (4.5), Hafnergasse -65
# (2), the axis 40 (6.5), Kirchgasse 150 (2.5), Nordwall 230 (4.5); the market 10 .. 70
block('A1', -415.5, 152.5, -347, 225.5)
block('A2', -343, 152.5, -231.75, 225.5)
block('A4', -123, 152.5, -64.5, 225.5)
block('B1', -415.5, 46.5, -347, 147.5)
block('B2', -343, 46.5, -270, 147.5)
block('B3', -266, 70, -194, 147.5)
block('B4', -190, 46.5, -127, 147.5)
block('B5', -123, 46.5, -64.5, 147.5)
block('C1', -415.5, -63, -347, 33.5)
block('C2', -343, -63, -270, 33.5)
block('C3', -266, -63, -194, 10)
block('C4', -190, -63, -127, 33.5)
block('C5', -123, -63, -64.5, 33.5)
block('D1', -415.5, -165.5, -347, -67)
block('D2', -343, -165.5, -231.75, -67)
block('D3', -228.25, -165.5, -127, -67)
block('D4', -123, -165.5, -64.5, -67)
# between the Ostwall and the bank path: deep plots of the tanners, their front on the Ostwall
block('E1', -55.5, 46.5, -1.5, 225.5)
block('E2', -55.5, -165.5, -1.5, 33.5)
# the station quarter
block('S1', -495.5, 48, -424.5, 145.5)
block('S2', -495.5, -60.5, -424.5, 32)

fill_block('A1', 'ns', 'lane', 'main', reserve={('f', 1): ('school', 'Schule', 3)})
fill_block('A2', 'ns', 'lane', 'main')
fill_block('A4', 'we', 'lane', 'lane')
fill_block('B1', 'ns', 'main', 'lane')
fill_block('B2', 'we', 'market', 'lane')
fill_block('B3', 'ns', 'market', 'lane', reserve={('f', 2): ('town_hall', 'Rathaus', 3)})
fill_block('B4', 'we', 'lane', 'market')
fill_block('B5', 'we', 'lane', 'lane')
fill_block('C1', 'ns', 'lane', 'main')
fill_block('C2', 'we', 'market', 'lane')
fill_block('C3', 'ns', 'lane', 'market', reserve={('b', 3): ('clock_workshop', 'Uhrmacherei Haberland', 1)})
fill_block('C4', 'we', 'lane', 'market')
fill_block('C5', 'we', 'lane', 'main')
fill_block('D1', 'ns', 'lane', 'lane')
fill_block('D2', 'ns', 'lane', 'lane')
fill_block('D3', 'ns', 'lane', 'lane')
fill_block('D4', 'we', 'lane', 'lane')
fill_block('E1', 'we', 'lane', 'lane', lo=9.0, hi=15.0, one_sided=True)
fill_block('E2', 'we', 'lane', 'lane', lo=9.0, hi=15.0, one_sided=True)
fill_block('S1', 'ns', 'main', 'quarter', lo=12.0, hi=18.0, reserve={('f', 1): ('post', 'Post', 2)})
fill_block('S2', 'ns', 'quarter', 'main', lo=12.0, hi=18.0)

# the shops' names: those at the market first, then along the main streets
for where in ('market', 'main'):
    for it in items:
        if it['kind'] == 'parcel' and it.get('where') == where and it['sub'] == 'shop' and not it.get('name') and named[0] < len(shop_names):
            it['name'] = shop_names[named[0]]
            named[0] += 1

# the inn at the market (B4's first parcel on the market side) and the church on its square
inn = [it for it in items if it['kind'] == 'parcel' and (-190.0, 46.5) in [(float(x), float(y)) for x, y in it['at']]]
if inn:
    inn[0].update(sub='inn', name='Gasthaus Zum Goldenen Hirsch', floors=(3, 3), build=[('timber', 70), ('plaster', 30)], roof='half_hip')
# the church north of its square, the churchyard around it
add('special', name='Stadtkirche St. Martin', sub='church', at=rect(-200, 176, -150, 221))
add('green', name='Kirchhof', sub='garden', at=[(-228, 176), (-127, 176), (-127, 225.5), (-228, 225.5)])

# the station and the castle
add('special', name='Bahnhof', sub='station', at=rect(-612, 0, -572, 80))
add('special', name='Schloß Hohenkalm', sub='castle', at=[(370, 305), (450, 305), (455, 385), (372, 388)])

# the village Erlenried: farms along its street, the chapel on its square
for (x0, x1) in ((490, 580), (640, 760)):
    xs = [x0]
    for w in cuts(x1 - x0, 18.0, 26.0):
        xs.append(round(xs[-1] + w, 2))
    xs[-1] = x1
    for a, b in zip(xs[:-1], xs[1:]):
        parcel([(a, -796), (b, -796), (b, -756), (a, -756)], 'farm')
xs = [490]
for w in cuts(270, 18.0, 26.0):
    xs.append(round(xs[-1] + w, 2))
xs[-1] = 760
for a, b in zip(xs[:-1], xs[1:]):
    parcel([(a, -844), (b, -844), (b, -804), (a, -804)], 'farm')
add('special', name='Kapelle Erlenried', sub='chapel', at=rect(595, -746, 625, -724))

# the estate Lindenhof: the manor north of its court, barns west and south
add('special', name='Gut Lindenhof', sub='estate', at=rect(-895, 700, -845, 742))
parcel(rect(-950, 645, -900, 695), 'farm', use='yard', name='Scheune')
parcel(rect(-895, 590, -850, 640), 'farm', use='yard', name='Stall')

# ---------------------------------------------------------------- green and land

def green(kind, name, pts):
    add('green', name=name, sub=kind, at=pts)


green('meadow', 'Festwiese', rect(-240, -430, -30, -280))
green('cemetery', 'Friedhof', rect(-400, 262, -300, 340))
green('park', 'Schloßpark', [(300, 240), (560, 220), (600, 480), (320, 520)])
add('water', name='Schloßteich', sub='pond', at=[(450, 410), (520, 400), (532, 450), (462, 466)])
green('forest', 'Hohenkalmer Wald', [(650, -300), (1536, -300), (1536, 1536), (400, 1536), (380, 700), (620, 560), (650, 300)])
green('forest', 'Lindenhofer Holz', [(-1536, 900), (-1100, 900), (-1000, 1536), (-1536, 1536)])
green('forest', 'Südholz', [(-1536, -1536), (-900, -1536), (-1000, -1100), (-1536, -900)])
green('field', 'Oberfeld', rect(-1050, 450, -960, 620))
green('field', 'Lindenäcker', rect(-1300, 480, -1100, 760))
green('meadow', 'Lindenwiese', rect(-1000, 740, -860, 860))
green('field', 'Westfeld', rect(-1300, -600, -800, -200))
green('field', 'Mittelfeld', rect(-1300, -150, -760, 300))
green('meadow', 'Kalmewiesen', [(120, -1100), (230, -1100), (300, -1500), (180, -1500)])
green('field', 'Erlenrieder Feld', rect(480, -1000, 800, -860))
green('field', 'Nordfeld', rect(480, -700, 800, -560))
green('meadow', 'Bachwiese', [(140, 300), (260, 330), (280, 480), (160, 560)])
green('garden', 'Gärten am Ostwall', [(4, 150), (10, 150), (14, 225), (4, 225)])
# the valley north of the town between the railway and the river, south of it, east of the river
green('field', 'Nordacker', rect(-560, 420, -80, 780))
green('meadow', 'Obere Kalmewiesen', [(-5, 420), (40, 420), (60, 900), (10, 900)])
green('field', 'Langer Acker', rect(-560, 840, -80, 1250))
green('garden', 'Obstwiese am Nordwall', rect(-280, 262, -90, 380))
green('field', 'Südacker', rect(-560, -500, -280, -900))
green('meadow', 'Schützenwiese', rect(-260, -480, -60, -900))
green('field', 'Kalmeacker', [(220, -120), (560, -150), (600, -520), (330, -560)])
green('meadow', 'Erlenwiese', rect(820, -900, 1100, -620))
green('forest', 'Erlenholz', [(900, -1536), (1536, -1536), (1536, -980), (1150, -1050)])
green('forest', 'Feldgehölz', [(-1480, 120), (-1340, 90), (-1320, 220), (-1460, 260)])
green('field', 'Gutsacker', rect(-1300, 330, -1100, 460))

# walls: what is left of the town wall, the park's wall, the cemetery's fence
add('wall', name='Stadtmauer', sub='town_wall', height=6.0, at=[(-425, 238), (-300, 238)])
add('wall', name='Stadtmauer', sub='town_wall', height=6.0, at=[(-428, -60), (-428, -178), (-300, -178)])
add('wall', name='Parkmauer', sub='park_wall', height=2.5, at=[(330, 512), (595, 474), (575, 300)])
add('wall', name='', sub='fence', height=1.5, closed=True, at=rect(-398, 264, -302, 338))

# ---------------------------------------------------------------- points

def point(kind, name, x, y, angle=0.0, line=0):
    return add('point', name=name, sub=kind, at=[(x, y)], angle=angle, line=line)


point('fountain', 'Marktbrunnen', -250, 56)
point('monument', 'Stadtgründerdenkmal', -212, 24)
point('column', '', -196, 16)
point('column', '', -515, 75)
point('gate', 'Obertor', -420, 236, angle=90.0)
for x in range(-262, -190, 24):
    point('bench', '', x, 66, angle=180.0)
# lamps: gas in the old town, electric in the station quarter and on the bridge street
for x in range(-410, -270, 30):
    point('lamp', '', x, 45.5)
for x in range(-180, -60, 30):
    point('lamp', '', x, 45.5)
for x in range(-490, -420, 25):
    point('lamp_electric', '', x, 46.5)
for (x, y) in ((-262, 18), (-198, 18), (-262, 62), (-198, 62)):
    point('lamp', '', x, y)
# trees: along the bank path, on the station square, in the park
for y in range(-280, 230, 25):
    point('tree', '', 7, y)
for (x, y) in ((-565, 0), (-565, 80), (-512, 0), (-512, 80)):
    point('tree', '', x, y)
for (x, y) in ((330, 300), (350, 400), (420, 450), (500, 330), (540, 380), (340, 470), (560, 260), (480, 260)):
    point('tree', '', x, y)
for x in range(500, 760, 40):
    point('tree', '', x, -770)
for y in range(-260, 230, 50):
    point('bench', '', 5, y + 12, angle=270.0)

# the tram, its stops, the start point
tram = add('tram', name='Linie 1 Bahnhof – Schloß', at=[(-540, 40), (-270, 40), (-190, 40), (58, 40), (100, 45), (170, 85), (240, 150), (300, 215), (350, 262), (385, 280)])
for name, x, y in (('Bahnhof', -540, 40), ('Hohe Straße', -400, 40), ('Markt', -230, 40), ('Ostwall', -60, 40), ('Kalmeufer', 100, 45),
                   ('Schloßberg', 240, 150), ('Schloß', 385, 280)):
    point('stop', name, x, y, line=tram)
point('start', '', -560, 30, angle=90.0)


# ---------------------------------------------------------------- the file

def num(x):
    c = int(round(x * 100)) if x >= 0 else -int(round(-x * 100))
    a = abs(c)
    return ('-' if c < 0 else '') + '%d.%02d' % (a // 100, a % 100)


def q(s):
    return '"' + s.replace('\\', '\\\\').replace('"', '\\"') + '"'


ORDER = ['street', 'lane', 'path', 'tram', 'railway', 'river', 'water', 'square', 'block', 'parcel', 'special', 'green', 'wall', 'point', 'bridge']
SUBKEY = {'street': 'class', 'path': 'kind', 'river': 'kind', 'water': 'kind', 'square': 'kind', 'parcel': 'use', 'special': 'kind', 'green': 'kind',
          'wall': 'kind', 'point': 'kind', 'bridge': 'kind'}


def write(path_):
    out = ['citymap 1', 'name "Entwurf 1"', 'world -1536.00 -1536.00 1536.00 1536.00', 'next %d' % next_id[0]]
    for it in sorted(items, key=lambda i: (ORDER.index(i['kind']), i['id'])):
        k = it['kind']
        out.append('')
        out.append('%s %d' % (k, it['id']))
        if it.get('name'):
            out.append('  name ' + q(it['name']))
        if k in SUBKEY:
            out.append('  %s %s' % (SUBKEY[k], it['sub']))
        if k == 'street':
            out += ['  width ' + num(it['width']), '  sidewalk ' + num(it['sidewalk']), '  surface ' + it['surface']]
        elif k in ('lane', 'path'):
            out += ['  width ' + num(it['width']), '  surface ' + it['surface']]
        elif k == 'railway':
            out += ['  tracks %d' % it['tracks'], '  width ' + num(it['width'])]
        elif k == 'square':
            out.append('  surface ' + it['surface'])
        elif k == 'parcel':
            out.append('  floors %d %d' % it['floors'])
            out.append('  build ' + ' '.join('%s %d' % b for b in sorted(it['build'], key=lambda b: ['timber', 'plaster', 'brick', 'sandstone'].index(b[0]))))
            out.append('  roof ' + it['roof'])
        elif k == 'wall':
            out.append('  height ' + num(it['height']))
            if it.get('closed'):
                out.append('  closed')
        elif k == 'point':
            if it.get('angle'):
                out.append('  angle ' + num(it['angle']))
            if it.get('line'):
                out.append('  line %d' % it['line'])
        elif k == 'bridge':
            out += ['  width ' + num(it['width']), '  way %d' % it['way'], '  water %d' % it['water']]
        if k in ('street', 'lane', 'path') and it.get('open'):
            out.append('  open ' + it['open'])
        if it.get('derived'):
            out.append('  derived')
        for n, p in enumerate(it['at']):
            if k == 'river':
                out.append('  at %s %s %s' % (num(p[0]), num(p[1]), num(it['widths'][n])))
            else:
                out.append('  at %s %s' % (num(p[0]), num(p[1])))
    with open(path_, 'w', encoding='utf-8', newline='\n') as f:
        f.write('\n'.join(out) + '\n')


if __name__ == '__main__':
    write(sys.argv[1] if len(sys.argv) > 1 else 'entwurf_1.citymap')
    print('%d objects' % len(items))
