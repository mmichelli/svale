#!/usr/bin/env python3
"""Draws the pictures for Svale's website as SVG:  python3 web/draw.py

Two scenes by day and by evening, and the landscapes along the bottom of the coloured bands.  The rules
are the sister apps': flat shapes without outlines, animals and no people, no text.  The swallow is the
one in the icon, the same in every scene, and wears headphones when it works, as Elg does."""
import math
import os
import random

HERE = os.path.dirname(os.path.abspath(__file__))
IMG = os.path.join(HERE, "..", "site", "img")
ICON = os.path.join(HERE, "..", "packaging", "icons", "svale.svg")

DAY = dict(sky="#EAF2F9", sky2="#BCD7EE", sun="#FBE7A8", far="#A9BFD9", snow="#FBFDFE", mid="#86A89A", mid2="#6F9485", water="#B5D2EA", water2="#E6F1F9", shade="#0000001F",
           wall="#DCE8F3", wall2="#CDDDEC", wall3="#B9CCDF", floor="#EFE6D8", floor2="#E0D4C1", trim="#FFFFFF", trim2="#D5E0EC", clock="#FFFFFF", hand="#131C2B",
           table="#B9824A", table2="#9C6A38", table3="#D3A066", wood="#A9743F", wood2="#80542B", wood3="#C89255", brass="#E0BE72", brass2="#B8934A", paper="#FFFDF6", paper2="#E4E0D4", rule="#B7C0CC",
           b1="#3C66B0", b2="#274785", b3="#7FA3DE", cream="#FBE9CF", cream2="#E8CBA2", rust="#CB5A30", rust2="#A34222", beak="#5D5556", beak2="#2E2A2C", beak3="#8B8283", eye="#141B30", eye2="#3A4A78",
           leg="#7A5140", leg2="#54362A", snow2="#F5F6F3", navy="#1D3159", navy2="#3C5488", navy3="#131C2B",
           cam="#2B3447", cam2="#4A566E", cam3="#1B2231", lens="#7FA3DE", lens2="#DCE7FA", red="#D8432A", cloth="#C3DAEF", cloth2="#9DBBDA", cloth3="#DCEAF7")
EVENING = dict(DAY, sky="#263A66", sky2="#0E1830", sun="#EFE6C8", far="#2B3D63", snow="#A3B6D4", mid="#203243", mid2="#182838", water="#3B527F", water2="#7890BA", shade="#00000038",
               wall="#2A3A58", wall2="#23314C", wall3="#1A2640", floor="#3A4763", floor2="#303C56", trim="#C9D2DE", trim2="#8D9AAE", clock="#F1E7C6",
               table="#8A6238", table2="#6E4C29", table3="#A27847", wood="#8A6238", wood2="#644421", wood3="#A27847", brass="#B89A5C", brass2="#8F7440", paper="#E6E4DA", paper2="#B8B6AE", rule="#8D92A3",
               cloth="#7C9CC6", cloth2="#5F7FAB", cloth3="#9DB8DA")


# ---- Marks on paper. ----

def n(v):
    return f"{v:.1f}".rstrip("0").rstrip(".") if v % 1 else f"{v:g}"


def mix(a, b, t):
    return "#" + "".join(f"{round(int(a[i:i + 2], 16) * (1 - t) + int(b[i:i + 2], 16) * t):02X}" for i in (1, 3, 5))


def p(d, fill, more=""):
    return f'<path fill="{fill}" d="{d}"{more}/>'


def c(x, y, r, fill, more=""):
    return f'<circle cx="{n(x)}" cy="{n(y)}" r="{n(r)}" fill="{fill}"{more}/>'


def e(x, y, rx, ry, fill, turn=0):
    return f'<ellipse cx="{n(x)}" cy="{n(y)}" rx="{n(rx)}" ry="{n(ry)}" fill="{fill}"' + (f' transform="rotate({n(turn)} {n(x)} {n(y)})"' if turn else "") + "/>"


def box(x, y, wide, high, fill, round_=0):
    return f'<rect x="{n(x)}" y="{n(y)}" width="{n(wide)}" height="{n(high)}" fill="{fill}"' + (f' rx="{n(round_)}"' if round_ else "") + "/>"


def line(d, colour, wide, more=""):
    return f'<path fill="none" stroke="{colour}" stroke-width="{n(wide)}" stroke-linecap="round" stroke-linejoin="round" d="{d}"{more}/>'


def g(body, x=0, y=0, scale=1.0, flip=False, turn=0):
    return f'<g transform="translate({n(x)} {n(y)}) scale({-scale if flip else scale:g} {scale:g})' + (f' rotate({turn})' if turn else "") + f'">{body}</g>'


def fade(name, stops):
    return f'<linearGradient id="{name}" x1="0" y1="0" x2="0" y2="1">' + "".join(f'<stop offset="{o}" stop-color="{colour}" stop-opacity="{a}"/>' for o, colour, a in stops) + "</linearGradient>"


def smooth(points, closed=True):
    """A soft line through the middles of the points."""
    pts = list(points)
    if closed:
        mids = [((a[0] + b[0]) / 2, (a[1] + b[1]) / 2) for a, b in zip(pts, pts[1:] + pts[:1])]
        return f"M{n(mids[-1][0])} {n(mids[-1][1])}" + "".join(f"Q{n(q[0])} {n(q[1])} {n(m[0])} {n(m[1])}" for q, m in zip(pts, mids)) + "Z"
    d = f"M{n(pts[0][0])} {n(pts[0][1])}"
    for a, b in zip(pts[1:-1], pts[2:]):
        d += f"Q{n(a[0])} {n(a[1])} {n((a[0] + b[0]) / 2)} {n((a[1] + b[1]) / 2)}"
    return d + f"L{n(pts[-1][0])} {n(pts[-1][1])}"


def blob(r, x, y, rx, ry, count=11, rough=.22):
    return smooth([(x + rx * math.cos(a) * s, y + ry * math.sin(a) * s) for a, s in ((i / count * math.tau, 1 + r.uniform(-rough, rough)) for i in range(count))])


def along(x, y, length, across, angle):
    """A point so far along a direction, and so far to its side."""
    a = math.radians(angle)
    return f"{n(x + length * math.cos(a) - across * math.sin(a))} {n(y + length * math.sin(a) + across * math.cos(a))}"


def blade(x, y, length, wide, angle, blunt=.8):
    """The outline of a feather or a leaf: narrow at the root, widest late, and a point."""
    def at(f, s):
        return along(x, y, length * f, wide * s, angle)
    return f"M{n(x)} {n(y)}C{at(.2, -.62)} {at(blunt, -.68)} {at(1, 0)}C{at(blunt, .62)} {at(.25, .62)} {n(x)} {n(y)}Z"


def save(path, wide, high, body):
    with open(path, "w") as f:
        f.write(f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {wide} {high}" width="{wide}" height="{high}">{body}</svg>\n')
    print(f"{os.path.relpath(path, os.path.join(HERE, '..'))}  {os.path.getsize(path) / 1024:.1f} kB")


# ---- The land. ----


def fells(k, seed, ridge, base, light, dark, snow):
    """Peaks in hard light: one side pale and one in shade, gullies, and snow that lies where it can."""
    r = random.Random(seed)
    out = p("M" + "L".join(f"{x} {y}" for x, y in ridge) + f"L{ridge[-1][0]} {base}L{ridge[0][0]} {base}Z", light)
    for (lx, ly), (x, y), (rx, ry) in zip(ridge, ridge[1:], ridge[2:]):
        if not (y < ly and y < ry):
            continue
        spine, sx, sy = [(x, y)], x, y
        while sy < base:
            sy += r.uniform(22, 44)
            sx += r.uniform(-20, 30)
            spine.append((sx, sy))
        out += p(f"M{x} {y}L{rx} {ry}L{n(rx - (base - ry) * .34)} {base}L" + "L".join(f"{n(a)} {n(b)}" for a, b in reversed(spine)) + "Z", dark)
        out += line("".join(f"M{n(lx + (x - lx) * t)} {n(ly + (y - ly) * t + 16)}l{n(r.uniform(-8, 14))} {n(r.uniform(30, 70))}" for t in (.25, .42, .6, .78)), dark, 3, ' opacity=".6"')
        out += line("".join(f"M{n(x + (rx - x) * t)} {n(y + (ry - y) * t + 22)}l{n(r.uniform(-16, 4))} {n(r.uniform(26, 60))}" for t in (.3, .5, .72)), light, 3, ' opacity=".7"')
        if not snow:
            continue
        deep = snow * (base - y)

        def slope(ex, ey, t):
            return x + (ex - x) * t, y + (ey - y) * t
        for ex, ey, colour in ((lx, ly, k["snow"]), (rx, ry, k["snow2"])):
            t = min(.8, deep / (ey - y + 1))
            far = slope(ex, ey, t)
            zig = [(far[0] + (spine[1][0] - far[0]) * q, far[1] + (y + deep * .95 - far[1]) * q + (26 if i % 2 else -10) * r.uniform(.6, 1.2)) for i, q in enumerate((.16, .34, .5, .68, .84))]
            out += p(f"M{x} {y}L" + "L".join(f"{n(a)} {n(b)}" for a, b in [far] + zig + [(spine[1][0], spine[1][1])]) + "Z", colour)
        out += "".join(p(f"M{n(a)} {n(b)}l{n(r.uniform(5, 10))} 4l{n(r.uniform(-12, 2))} {n(r.uniform(26, 48))}Z", k["snow"]) for a, b in ((x - 46, y + deep + 26), (x - 14, y + deep + 40), (x - 80, y + deep + 48)) if b < base - 60)
    return out


def wave(level, *sines):
    return lambda x: level + sum(high * math.sin(x / long + phase) for high, long, phase in sines)


def slope(y, colour, end, wide=1200):
    return p(smooth([(x, y(x)) for x in range(-40, wide + 80, 40)], False) + f"L{wide + 60} {end}L-40 {end}Z", colour)


def spruce(x, y, high):
    """A spruce in three skirts, as a piece of a path."""
    w = high * .24
    return (f"M{n(x)} {n(y - high)}L{n(x + w * .5)} {n(y - high * .62)}L{n(x + w * .28)} {n(y - high * .64)}L{n(x + w * .8)} {n(y - high * .32)}L{n(x + w * .42)} {n(y - high * .34)}L{n(x + w)} {n(y)}"
            f"H{n(x - w)}L{n(x - w * .42)} {n(y - high * .34)}L{n(x - w * .8)} {n(y - high * .32)}L{n(x - w * .28)} {n(y - high * .64)}L{n(x - w * .5)} {n(y - high * .62)}Z")


def forest(r, y, colour, low, high, step, start=-20, stop=1220, thin=.15):
    d, x = "", start
    while x < stop:
        if r.random() > thin:
            d += spruce(x, y(x) + 5, r.uniform(low, high))
        x += step * r.uniform(.6, 1.5)
    return p(d, colour)


def grass(r, x, y, colour, high=24, count=5, wide=3):
    """A tuft, as thin blades from one root."""
    return line("".join(f"M{n(x + i * 2.4)} {n(y)}q{n((i - count / 2) * 2)} {n(-high * .6)} {n((i - count / 2) * high * .2 + r.uniform(-3, 3))} {n(-high * r.uniform(.65, 1.1))}" for i in range(count)), colour, wide)


def cabin(k, x, y, s):
    """A small house far off, with somebody at home."""
    lit = "#F3C45C" if k is EVENING else k["snow"]
    smoke = line("M36 -58c-10 -12 10 -20 0 -34c-8 -12 8 -18 2 -30", k["cloud"], 7, ' opacity=".8"')
    return g(smoke + box(30, -58, 12, 20, k["rock2"]) + box(-34, -26, 78, 26, k["mark"]) + p("M-44 -24L-28 -52H40L54 -24Z", k["turf3"]) + p("M-40 -24L-26 -52H40L43 -46H-20L-32 -24Z", k["turf"])
             + box(-22, -18, 14, 11, lit) + box(2, -18, 12, 18, k["dark"]) + box(22, -18, 14, 11, lit) + line("M-15 -18v11M29 -18v11", k["mark"], 1.5), x, y, s)


def peaks(r, low, high, step):
    out, x, up = [], -200.0, False
    while x < 4100:
        out.append((round(x), round(672 - (r.uniform(high * .72, high) if up else r.uniform(low, high * .5)))))
        x, up = x + step * r.uniform(.6, 1.4), not up
    return out


# ---- The swallow: one character, the same in every picture. ----
# Drawn from photographs of barn swallows: the chestnut sits on the bill and under it, a dark band crosses the breast,
# the head runs straight on into the back, and the bill points where the bird looks.

HEAD = "M242 388C236 314 318 190 476 180C592 174 670 250 670 355C670 468 576 549 466 549C356 549 250 468 242 388Z"
WING = "M560 448C656 436 734 502 764 600C786 676 824 744 880 808C889 819 880 832 867 828C756 800 646 746 590 654C552 588 532 508 560 448Z"


def on(a, b, c_, d, t):
    """The point so far along a curve from a to d."""
    s = 1 - t
    return tuple(s * s * s * a[i] + 3 * s * s * t * b[i] + 3 * s * t * t * c_[i] + t * t * t * d[i] for i in (0, 1))


def bird(k, working=True, tilt=12, gear=True):
    """The swallow, turned three quarters to the left, the middle of its feet at 0, 0 and about 690 high.
    At work it wears headphones and its far wing reaches forward; off work the wing is down, its eyes are shut and the headphones rest round its neck.
    Without its gear it is the bird alone, awake, as the mark at the top of the pages has it."""
    B, D, L, mid = k["b1"], k["b2"], k["b3"], mix(k["b1"], k["b2"], .55)
    w = lambda u, v: along(560, 452, u, v, 49.2)  # A point so far along the folded wing and so far across it.
    tail = (p("M650 676C742 744 836 846 912 966C919 978 933 972 929 958C892 826 822 706 724 610Z", L) + p("M650 676C742 744 836 846 912 966C919 978 933 972 929 958C920 926 909 895 896 865C830 780 760 712 676 650Z", B)
            + p("M596 708C654 790 704 886 738 1000C742 1012 756 1010 757 997C760 876 736 748 680 652Z", L) + p("M596 708C654 790 704 886 738 1000C742 1012 756 1010 757 997C758 955 756 912 750 870C716 790 678 726 630 668Z", B)
            + line("M700 700C770 770 840 850 900 940M640 730C686 800 720 880 744 968", D, 4, ' opacity=".55"') + e(800, 762, 13, 30, k["snow2"], -42) + e(706, 800, 12, 30, k["snow2"], -20))
    belly = (p("M322 468C262 562 276 704 366 772C448 830 584 816 652 748C726 674 716 548 640 462C560 392 390 380 322 468Z", k["cream"])
             + p("M366 772C448 830 584 816 652 748C704 694 716 616 692 548C672 662 606 746 494 772C448 782 404 780 358 765Z", k["cream2"])
             + line("M352 612q11 9 22 0M408 588q11 9 22 0M330 668q11 9 22 0M392 652q11 9 22 0M452 632q11 9 22 0M372 716q11 9 22 0M440 700q11 9 22 0M498 676q11 9 22 0", k["cream2"], 5))
    feet = "".join(line(f"M{x} 786V828M{x - 30} 846L{x} 828L{x + 26} 846M{x} 828V852", k["leg"], 15) + line(f"M{x - 30} 846l-4 3M{x + 26} 846l4 3M{x} 852v4", k["leg2"], 9) for x in (430, 540))
    nape = p("M650 300C684 372 716 450 750 566L690 520L620 470Z", D)
    wing = (f'<clipPath id="wing"><path d="{WING}"/></clipPath>' + p(WING, D) + '<g clip-path="url(#wing)">'
            + p(f"M{w(-30, -130)}L{w(330, -130)}C{w(384, -40)} {w(404, 6)} {w(396, 30)}C{w(386, 52)} {w(356, 58)} {w(332, 52)}C{w(262, 76)} {w(160, 80)} {w(60, 64)}C{w(20, 52)} {w(-14, 30)} {w(-30, 0)}Z", mid)
            + p(f"M{w(-30, -130)}L{w(196, -130)}C{w(240, -60)} {w(252, -12)} {w(246, 8)}C{w(238, 28)} {w(212, 36)} {w(194, 32)}C{w(142, 48)} {w(80, 48)} {w(30, 34)}C{w(0, 26)} {w(-16, 10)} {w(-30, 0)}Z", B)
            + line(f"M{w(70, 26)}C{w(120, 34)} {w(170, 30)} {w(214, 12)}M{w(170, 60)}C{w(230, 62)} {w(300, 52)} {w(360, 30)}", L, 12)
            + line(f"M{w(262, 92)}C{w(330, 86)} {w(400, 62)} {w(452, 26)}M{w(300, 72)}C{w(350, 62)} {w(392, 44)} {w(430, 14)}", mid, 5) + "</g>"
            + line(f"M{w(24, -44)}C{w(70, -78)} {w(130, -84)} {w(186, -72)}", L, 9, ' opacity=".7"'))
    band = p("M286 486C340 560 520 580 606 498L622 430H290Z", D) + "".join(c(*on((280, 474), (336, 548), (520, 568), (610, 486), t), 25, D) for t in (.06, .17, .28, .39, .5, .61, .72, .83, .94))
    reach = (p("M386 456C330 430 236 408 108 392C96 391 90 402 100 409C190 470 296 520 386 550Z", D) + p("M386 456C330 430 236 408 108 392C100 391 95 396 96 402C190 426 300 462 386 508Z", B)
             + line("M340 448C286 428 226 414 172 406", L, 9) + line("M300 486C250 464 196 444 150 430", mid, 5))
    skin = (f'<clipPath id="head"><path d="{HEAD}"/></clipPath>' + p(HEAD, B) + '<g clip-path="url(#head)">'
            + p("M580 150C650 390 545 520 392 548L392 660H760V150Z", D)
            + p("M226 394C262 376 292 380 318 392C352 406 392 404 428 390C478 372 532 388 548 424C544 488 482 536 404 534L404 660H200Z", k["rust"])
            + p("M548 424C543 413 535 404 525 397C518 464 446 510 346 517C330 519 316 518 300 514L300 660H404L404 534C482 536 544 488 548 424Z", k["rust2"])
            + line("M300 436q9 8 18 0M352 462q10 8 20 0M414 452q10 8 20 0M470 420q10 8 20 0M380 494q10 8 20 0", k["rust2"], 5, ' opacity=".75"') + "</g>"
            + line("M392 214C428 200 474 198 510 209", L, 16) + line("M534 218q14 6 24 16", L, 10, ' opacity=".6"')
            + p("M304 372C296 340 304 296 336 276C362 262 392 272 404 300C412 326 406 356 394 374C366 360 330 358 304 372Z", k["rust"]))
    bill = (p("M304 378C322 354 370 351 396 376C384 398 350 418 314 437C303 443 291 438 291 426C292 409 296 392 304 378Z", k["beak2"]) + p("M304 378C322 354 370 351 396 376C366 385 332 387 304 378Z", k["beak"])
            + line("M324 367C341 360 362 360 379 367", k["beak3"], 4) + e(347, 374, 6, 3, k["beak2"], -6))
    if working:
        eyes = (e(281, 348, 24, 34, k["eye"]) + c(274, 335, 10, "#FFFFFF") + e(462, 346, 40, 47, k["eye"]) + line("M436 372C446 388 472 392 490 378", k["eye2"], 5) + c(449, 328, 15, "#FFFFFF") + c(476, 367, 7, "#FFFFFF", ' opacity=".65"'))
        behind = line("M676 336C676 236 594 160 476 164C386 170 318 214 300 300", k["navy"], 32) + line("M684 300C672 222 590 150 476 154C400 158 340 190 304 236", k["navy2"], 5)
        neck = ""
        phones = line("M672 312L676 346", k["navy2"], 16) + e(642, 394, 50, 70, k["navy3"], -6) + e(658, 394, 44, 64, k["navy"], -6) + e(665, 394, 27, 43, k["navy2"], -6) + line("M658 358q20 10 22 40", L, 5, ' opacity=".7"')
    else:
        eyes, behind, phones, reach = line("M258 350Q281 370 302 350M424 350Q462 380 500 350", k["eye"], 9), "", "", ""
        neck = (e(330, 548, 32, 42, k["navy3"], -16) + e(322, 550, 28, 38, k["navy"], -16) + e(318, 551, 16, 24, k["navy2"], -16)
                + e(590, 552, 36, 46, k["navy3"], 12) + e(598, 554, 32, 42, k["navy"], 12) + e(603, 555, 19, 28, k["navy2"], 12))
    if not gear: behind = phones = neck = reach = ""
    head = f'<g transform="rotate({-tilt} 455 362)">{behind}{skin}{bill}{eyes}{phones}</g>'
    return f'<g transform="translate(-485 -852)">{tail}{belly}{feet}{nape}{wing}{band}{reach}{head}{neck}</g>'


def mark():
    """The swallow on a wire in a round sky: the mark at the top of every page.  Its ring turns light where the page is dark."""
    sky = '<circle cx="512" cy="530" r="372"/>'
    return ('<style>.ring{stroke:#1D3159}@media(prefers-color-scheme:dark){.ring{stroke:#EEF3F9}}</style>' + f'<clipPath id="sky">{sky}</clipPath>' + sky.replace("/>", ' fill="#98C4EA" class="ring" stroke-width="28"/>')
            + '<path clip-path="url(#sky)" fill="none" stroke="#1D3159" stroke-width="20" d="M100 834Q512 874 940 834"/>' + g(bird(DAY, gear=False), 500, 846, .86))


# ---- The room and what stands in it. ----

def camera(k, high=150, covered=False):
    """A camera on its tripod, looking left, the tripod's middle at 0, 0 and its head so high.  Covered, it wears a cloth and its lamp is out."""
    wide = 70 + high * .22
    legs = (line(f"M0 0V{n(high * .46)}", k["cam3"], 12) + line(f"M{n(-wide * .46)} {n(high * .46)}H{n(wide * .46)}", k["cam2"], 6)
            + "".join(line(f"M0 0L{n(x * .55)} {n(high * .55)}", k["cam3"], 14) + line(f"M{n(x * .55)} {n(high * .55)}L{n(x)} {high}", k["cam2"], 9) + g(box(-9, -11, 18, 22, k["cam"], 4), x * .55, high * .55, 1, turn=-math.degrees(math.atan2(x, high)))
                      + e(x, high, 13, 6, k["cam3"]) for x in (-wide, wide)))
    head = (box(-36, -30, 72, 14, k["cam3"], 5) + box(-24, -18, 48, 22, k["cam2"], 6) + c(30, -6, 8, k["cam3"]) + c(30, -6, 3.5, k["cam2"]) + line("M16 -8L104 38", k["cam3"], 9) + line("M82 27L108 40", k["cam2"], 14))
    seen = (box(-92, -110, 88, 56, k["cam3"], 6) + box(-87, -105, 78, 46, k["wall"], 3) + box(-87, -74, 78, 15, k["floor"]) + box(-80, -84, 34, 22, k["table"], 2) + box(-80, -86, 34, 5, k["table3"], 2)
            + line("M-60 -86c0 -14 -6 -12 -10 -12", k["cam3"], 2.5) + c(-17, -97, 4, k["red"]))
    body = (box(-116, -150, 232, 120, k["cam"], 18) + box(-116, -150, 232, 30, k["cam2"], 14) + box(-116, -132, 232, 14, k["cam2"]) + line("M-104 -141H-30", k["cam"], 3, ' opacity=".5"') + seen
            + c(20, -98, 6, k["cam2"]) + c(40, -98, 6, k["cam2"]) + c(60, -98, 6, k["lens"]) + c(44, -64, 19, k["cam2"]) + c(44, -64, 11, k["cam3"]) + line("M44 -64l7 -9", k["cam2"], 3) + line("M84 -104v50M96 -104v50", k["cam2"], 3)
            + box(-206, -126, 96, 72, k["cam2"], 8) + box(-180, -130, 15, 80, k["cam3"], 4) + box(-152, -128, 9, 76, k["cam"], 3) + p("M-204 -134L-242 -146V-34L-204 -46Z", k["cam"]) + e(-242, -90, 10, 54, k["lens"]) + e(-245, -106, 4, 20, k["lens2"])
            + box(112, -142, 52, 42, k["cam2"], 8) + box(158, -148, 16, 54, k["cam3"], 6)
            + line("M-56 -150v-20q0 -10 10 -10h100q10 0 10 10v20", k["cam3"], 11) + line("M-30 -180h70", k["cam2"], 3, ' stroke-dasharray="3 6"')
            + box(-196, -202, 150, 20, k["cam3"], 10) + box(-196, -204, 64, 24, k["cam2"], 12) + line("M-184 -192h40", k["cam3"], 3, ' stroke-dasharray="3 5"') + box(-70, -184, 12, 10, k["cam3"]))
    if covered:
        top = (p("M-262 -168C-190 -262 110 -262 188 -172C200 -112 194 -64 186 -10C140 -34 76 -10 6 -30C-64 -10 -160 -36 -256 -10C-266 -76 -272 -128 -262 -168Z", k["cloth"])
               + line("M-180 -212C-186 -140 -178 -78 -186 -28M-62 -232C-54 -160 -68 -90 -60 -26M72 -226C84 -160 70 -92 82 -28", k["cloth2"], 5)
               + p("M-256 -10C-160 -36 -64 -10 6 -30C76 -10 140 -34 186 -10L184 -26C140 -48 76 -26 6 -44C-64 -26 -160 -50 -256 -28Z", k["cloth2"]) + line("M-236 -172C-176 -222 -60 -236 40 -230", k["cloth3"], 6))
    else:
        top = box(90, -160, 12, 12, k["cam3"], 3) + c(96, -168, 26, k["red"], ' opacity=".22"') + c(96, -168, 13, k["red"]) + c(92, -172, 4, "#FFFFFF", ' opacity=".7"')
    return e(0, 4, wide + 46, 12, k["shade"]) + g(legs + head + body + top, 0, -high)


def stool(k, high=150):
    """A wooden stool, the middle of its feet at 0, 0."""
    leg = lambda a, b: p(f"M{a - 8} {16 - high}H{a + 8}L{b + 6} 0H{b - 6}Z", k["wood"])
    return (e(0, 4, 116, 12, k["shade"]) + p(f"M-7 {16 - high}H7L5 -8H-5Z", k["wood2"]) + box(-62, -high * .44, 124, 10, k["wood2"], 5) + leg(-52, -70) + leg(52, 70)
            + box(-92, -high, 184, 26, k["wood"], 12) + box(-92, -high, 184, 10, k["wood3"], 5) + line(f"M-60 {14 - high}h36M10 {17 - high}h52", k["wood2"], 2.5, ' opacity=".6"'))


def microphone(k, on=True):
    """A table microphone on a bent neck; its ring is red while the room is heard."""
    lamp = k["red"] if on else k["cam3"]
    return (e(0, 2, 62, 9, k["shade"]) + e(0, -7, 50, 13, k["cam3"]) + e(0, -11, 50, 13, k["cam2"]) + e(0, -12, 34, 8, k["cam"]) + c(26, -11, 5, lamp) + box(-12, -30, 20, 20, k["cam3"], 5)
            + line("M-2 -26C-10 -120 12 -190 66 -214", k["cam"], 8) + line("M-3 -40C-4 -52 -4 -64 -3 -76", k["cam2"], 8, ' stroke-dasharray="1 7"')
            + g(box(-13, -52, 26, 66, k["cam"], 13) + box(-13, -52, 26, 30, k["cam2"], 13) + line("M-6 -44h12M-7 -37h14M-6 -30h12", k["cam"], 2.5) + box(-13, -20, 26, 7, k["red"] if on else k["cam3"]), 66, -214, 1, turn=64))


def gavel(k):
    """A gavel, its head on the sounding block and its handle on the desk."""
    return (e(10, 2, 122, 9, k["shade"]) + box(-64, -20, 108, 20, k["wood2"], 7) + box(-64, -20, 108, 8, k["wood"], 4) + line("M-6 -52L120 -10", k["wood3"], 13) + line("M62 -30l10 -3M82 -23l10 -3", k["wood2"], 14)
            + g(box(-46, -30, 92, 60, k["wood"], 12) + box(-46, -30, 18, 60, k["wood2"], 8) + box(28, -30, 18, 60, k["wood2"], 8) + box(-46, -30, 92, 11, k["wood3"], 6) + line("M-20 -24v48M20 -24v48", k["wood2"], 3, ' opacity=".6"'), -10, -54, 1, turn=-70))


def desk(k, on=True):
    """The chair's desk with the gavel, the agenda and the microphone on it, its left foot at 0, 0."""
    sheet = p("M150 -202H214L226 -184H156Z", k["paper2"]) + p("M144 -204H208L220 -186H150Z", k["paper"]) + line("M158 -199h40M160 -194h44M162 -189h36", k["rule"], 2)
    return (e(160, 4, 204, 13, k["shade"]) + box(14, -172, 292, 172, k["table"]) + box(34, -148, 252, 126, k["table2"], 9) + box(42, -140, 236, 110, k["table"], 6) + line("M48 -134H272", k["table3"], 3, ' opacity=".7"')
            + box(128, -126, 64, 18, k["brass"], 4) + box(136, -119, 48, 4, k["brass2"], 2) + box(6, -14, 308, 14, k["table2"], 3)
            + p("M22 -208H298L320 -178H0Z", k["table3"]) + box(0, -178, 320, 16, k["table2"], 4) + line("M4 -176H316", k["table"], 3) + sheet + g(gavel(k), 86, -188, .58) + g(microphone(k, on), 268, -190, .7, flip=True))


def clock(k):
    """A wall clock, its middle at 0, 0."""
    return (c(5, 7, 60, k["wall2"]) + c(0, 0, 60, k["trim2"]) + c(0, 0, 51, k["clock"]) + line("".join(f"M{along(0, 0, 39, 0, a)}L{along(0, 0, 45, 0, a)}" for a in range(0, 360, 30)), k["hand"], 3.5)
            + line("M0 0L-15 -27", k["hand"], 6) + line("M0 0L27 9", k["hand"], 4.5) + c(0, 0, 5.5, k["rust"]))


def room(k):
    """A nearly empty council chamber: a panelled wall, a pale floor, a clock, and one window on the fjord."""
    wall = (box(0, 0, 1200, 660, k["wall"]) + box(0, 470, 1200, 190, k["wall2"]) + box(0, 466, 1200, 10, k["wall3"]) + box(0, 462, 1200, 5, k["trim2"])
            + "".join(box(x, 498, 212, 118, k["wall3"], 6) + box(x + 5, 503, 202, 108, k["wall2"], 4) for x in range(-110, 1200, 240)) + box(0, 634, 1200, 22, k["wall3"]))
    floor = (box(0, 652, 1200, 244, k["floor"]) + box(0, 652, 1200, 8, k["floor2"]) + line("".join(f"M{x} 660L{n(600 + (x - 600) * 1.9)} 896" for x in range(100, 1200, 200)), k["floor2"], 3)
             + line("M0 742H300M420 742H1200M0 826H640M760 826H1200", k["floor2"], 2.5, ' opacity=".7"'))
    view = (box(88, 96, 300, 330, k["sky2"]) + box(88, 250, 300, 176, k["sky"]) + c(318, 160, 28, k["sun"]) + p("M112 176q10 -18 30 -14q12 -16 32 -6q22 -2 24 20Z", k["snow"], ' opacity=".8"')
            + p("M88 320L150 236L196 286L262 190L330 280L388 240V400H88Z", k["far"]) + p("M262 190L296 238L276 232L262 250L248 230L232 240Z", k["snow"]) + p("M150 236L172 266L154 262L144 274Z", k["snow"])
            + p("M88 352C160 330 260 346 388 330V426H88Z", k["mid"]) + "".join(p(f"M{x} 338l9 -22l9 22Z", k["mid2"]) for x in (112, 128, 150, 300, 322, 344)) + box(88, 380, 300, 46, k["water"]) + line("M120 398h60M230 408h80M300 392h50", k["water2"], 3))
    window = (box(74, 82, 344, 386, k["wall2"], 10) + box(66, 74, 344, 386, k["trim2"], 10) + box(74, 82, 328, 362, k["trim"], 6) + view + line("M238 96v330M88 262h300", k["trim"], 12) + line("M88 96v330M88 96h300", k["trim2"], 4)
              + box(56, 440, 364, 22, k["trim"], 6) + box(56, 454, 364, 8, k["trim2"], 4))
    return wall + floor + g(window, 10, -16, .8) + g(clock(k), 566, 150)


def scene_home(k):
    """The swallow films the meeting: on a stool with headphones on, a wing on the camera, the red lamp lit, and the chair's desk ready with gavel, agenda and microphone."""
    return room(k) + g(desk(k), 14, 742) + g(camera(k, 388), 555, 776, .8) + g(stool(k), 894, 776) + g(bird(k), 894, 626, .62)


def scene_closed(k):
    """A closed session: the camera is under a cloth, the microphone's ring is dark, and the swallow has taken its headphones off and shut its eyes."""
    return room(k) + g(desk(k, False), 14, 742) + g(camera(k, 388, True), 555, 776, .8) + g(stool(k), 894, 776) + g(bird(k, False), 894, 626, .62)


# ---- The landscapes behind the bands: 3840 wide, plain sky above, scenery along the bottom. ----

def bands():
    r = random.Random(12)
    k = dict(snow="#5E76A8", snow2="#46608F")
    wood, shore, near = wave(588, (10, 170, 1), (6, 67, 0)), wave(628, (5, 230, 2), (2, 80, 1)), wave(652, (7, 210, 0), (3, 60, 2))
    glints = line("".join(f"M{n(r.uniform(0, 3840))} {n(r.uniform(634, 648))}h{n(r.uniform(16, 80))}" for _ in range(90)), "#3F5C92", 2.5)
    fjord = (fells(k, 3, peaks(r, 70, 168, 150), 672, "#263B66", "#21345C", 0) + fells(k, 4, peaks(r, 60, 212, 190), 672, "#314A7C", "#283E6B", .24) + forest(r, wood, "#1B2C4F", 22, 46, 19, 0, 3860, .25) + slope(wood, "#1F3158", 672, 3840)
             + slope(shore, "#2B4474", 672, 3840) + glints + slope(near, "#16254A", 672, 3840) + line("".join(f"M{n(x)} {n(near(x) + 3)}q1 -8 {n(r.uniform(-5, 5))} {n(-r.uniform(9, 20))}" for x in (r.uniform(0, 3840) for _ in range(420))), "#16254A", 2.6))
    save(os.path.join(IMG, "bg-fjord.svg"), 3840, 672, fjord)
    for name, (back, wood_, front, blades, pale) in (("meadow", ("#CBE0C0", "#A9C99F", "#BBD6A6", "#9DBF86", "#F4F1D8")), ("meadow-dusk", ("#22352F", "#1D2E29", "#2A4038", "#35503F", "#3D5A49"))):
        r = random.Random(4)
        ridge, mid, near = wave(556, (24, 260, 0), (9, 90, 1)), wave(604, (15, 210, 2), (6, 70, 0)), wave(642, (10, 240, 4), (4, 66, 1))
        specks = "".join(c(x, mid(x) + 8 + r.random() * 30, r.uniform(2, 3.4), pale) for x in (r.uniform(0, 3840) for _ in range(260)))
        tufts = line("".join(f"M{n(x)} {n(near(x) + 3 + r.random() * 26)}q1 -8 {n(r.uniform(-5, 5))} {n(-r.uniform(9, 18))}" for x in (r.uniform(0, 3840) for _ in range(520))), blades, 2.6)
        save(os.path.join(IMG, f"bg-{name}.svg"), 3840, 672, slope(ridge, back, 672, 3840) + forest(r, mid, wood_, 20, 48, 30, 0, 3860, .5) + slope(mid, mix(back, front, .5), 672, 3840) + specks + slope(near, front, 672, 3840) + tufts)


if __name__ == "__main__":
    save(os.path.join(IMG, "svale-mark.svg"), 1024, 1024, mark())
    for name, draw in (("home", scene_home), ("closed", scene_closed)):
        for when, k in (("day", DAY), ("evening", EVENING)):
            save(os.path.join(IMG, f"scene-{name}-{when}.svg"), 1200, 896, draw(k))
    bands()
