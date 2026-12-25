#!/usr/bin/env python3
"""Draws the room that Svale films in its own pictures: somebody speaking at a lectern, two more at a table,
a slide on the wall, and those who came.  scripts/site-pictures.py runs it.  Usage: design/room.py > room.svg"""
o=[]; a=o.append
a('<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 1280 720"><rect width="1280" height="720" fill="#C48A55"/>')
for x in range(0,1280,40): a(f'<path fill="#{"B87D49" if x%80 else "CB935F"}" d="M{x} 0h36v430h-36z"/>')
# a window with a fjord
a('<g transform="translate(90 50)"><path fill="#F5EBDD" d="M-14-14h288v288h-288z"/><path fill="#BFDDF4" d="M0 0h260v260H0z"/><path fill="#7F9DC0" d="M0 150L60 70 110 128 165 40 260 150V200H0z"/><path fill="#fff" d="M165 40l-26 42 18-6 12 12 10-10 14 8zM60 70l-17 23 13-4 9 8 9-10z"/><path fill="#4E7D5B" d="M0 172q70-30 130-6t130-12v60H0z"/><path fill="#3F74A8" d="M0 198h260v62H0z"/><path stroke="#BFDDF4" stroke-width="3" d="M30 222h56M150 236h70M70 246h40"/><path fill="#F5EBDD" d="M124 0h12v260h-12zM0 124h260v12H0z"/></g>')
# the slide on the wall: what is being talked about, and how it went
a('<g transform="translate(748 34)"><path fill="#8A5630" d="M-10-10h440v252h-440z"/><path fill="#F7F3EA" d="M0 0h420v232H0z"/><path fill="#1B2F5B" d="M28 28h170v16H28z"/><path fill="#A9B4C4" d="M28 66h132v9H28zM28 88h150v9H28zM28 110h104v9H28z"/>'
  '<path fill="none" stroke="#C9CED6" stroke-width="3" d="M226 196h168"/>'
  + ''.join(f'<path fill="{c}" d="M{236+n*40} {196-h}h26v{h}h-26z"/>' for n,(h,c) in enumerate(((34,"#A9B4C4"),(58,"#7F9DC0"),(96,"#3F74A8"),(138,"#1B2F5B")))) +
  '<path fill="#4E7D5B" d="M40 196c0-34 10-40 6-62 16 18 8 40 14 62zM76 196c2-26 12-30 10-48 12 14 6 32 8 48zM112 196c-2-30 8-38 4-56 14 16 10 38 14 56z"/></g>')
def person(x,y,skin,hair,coat,style,s=1):
    a(f'<g transform="translate({x} {y}) scale({s})">')
    if style=="long": a(f'<path fill="{hair}" d="M-44-108c0-62 88-62 88 0 0 36 10 58 14 76h-116c4-18 14-40 14-76z"/>')
    a(f'<path fill="{coat}" d="M-92 96c0-84 26-112 66-118h52c40 6 66 34 66 118z"/><path fill="#fff" d="M-24-22L0 26 24-22z"/><path fill="{skin}" d="M-16-50h32v30q-16 20-32 0z"/><ellipse cy="-86" rx="35" ry="42" fill="{skin}"/>')
    if style=="long": a(f'<path fill="{hair}" d="M-37-86c-4-58 78-60 74 0-10-20-24-30-40-31-14 2-28 12-34 31z"/>')
    elif style=="short": a(f'<path fill="{hair}" d="M-38-84c-8-64 84-66 76 0-4-12-8-20-14-25-18 5-34 5-48 0-6 5-10 13-14 25z"/>')
    else: a(f'<path fill="{hair}" d="M-37-76c-6-14-4-30 4-40 2 14 0 26-4 40zM37-76c6-14 4-30-4-40-2 14 0 26 4 40z"/><path fill="{hair}" d="M-31-72c6 40 56 40 62 0-10 14-52 14-62 0z"/>')
    a('<g fill="#2A2628"><circle cx="-13" cy="-88" r="3.6"/><circle cx="13" cy="-88" r="3.6"/></g><path fill="none" stroke="#7A3B2C" stroke-width="3" stroke-linecap="round" d="M-9-64q9 7 18 0"/></g>')
mic=lambda x,y: a(f'<path fill="none" stroke="#22262E" stroke-width="5" stroke-linecap="round" d="M{x} {y}q2-38 26-50"/><path stroke="#22262E" stroke-width="13" stroke-linecap="round" d="M{x+26} {y-50}l9-7"/>')
# the one who speaks, at the lectern, with the swallow on its front
person(520,356,"#F2CBAA","#C98B3C","#1B2F5B","long",1.12)
a('<path fill="#8A5630" d="M416 432h208l-14 170H430z"/><path fill="#A86D3F" d="M400 416h240v22H400z"/>')
a('<g transform="translate(520 520) scale(.42) translate(-640 -150)"><path fill="#1B2F5B" stroke="#F5EBDD" stroke-width="10" d="M580 62h120v74q0 58-60 88-60-30-60-88z"/><path fill="#F5EBDD" d="M592 104c22 0 38 8 48 22 10-14 26-22 48-22-18 8-30 20-34 38l10 48-20-26-20 26 8-48c-6-18-20-30-40-38z"/></g>')
mic(436,418)
# two more at a table under the slide
person(850,416,"#EFC3A0","#6B4A35","#3E5F57","short"); person(1066,416,"#B97F58","#25211F","#7B3F4C","beard")
a('<path fill="#8A5630" d="M716 470h484l22 132H694z"/><path fill="#A86D3F" d="M700 454h516v24H700z"/><path fill="#965F36" d="M770 500h376v76H770z"/>')
mic(780,456); mic(1140,456)
for x in (900,1010): a(f'<path fill="#fff" d="M{x} 448l64-6 8 12h-66z"/>')
a('<path fill="#5C6F86" d="M0 596h1280v124H0z"/>')
# those who came, from behind
for x,h,c in ((90,"#8D8F96","#2F4672"),(310,"#3A2A22","#5B3A48"),(530,"#B07B3E","#24433F"),(750,"#2A2426","#3B4B63"),(970,"#D9D3C8","#6A4532"),(1190,"#6E4630","#27395F")):
    a(f'<path fill="{c}" d="M{x-98} 720c0-52 34-74 98-78 64 4 98 26 98 78z"/><path fill="{h}" d="M{x-37} 634c-10-68 84-68 74 0-4 22-18 32-37 32s-33-10-37-32z"/>')
a('</svg>'); print('\n'.join(o))
