#!/usr/bin/env python3
"""Draws the council chamber that Svale films in its own pictures; scripts/site-pictures.py runs it.  Usage: design/chamber.py > chamber.svg"""
o=[]; a=o.append
a('<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 1280 720"><rect width="1280" height="720" fill="#C48A55"/>')
for x in range(0,1280,40): a(f'<path fill="#{"B87D49" if x%80 else "CB935F"}" d="M{x} 0h36v430h-36z"/>')
for x in (90,930):  # windows with a fjord
    a(f'<g transform="translate({x} 50)"><path fill="#F5EBDD" d="M-14-14h288v288h-288z"/><path fill="#BFDDF4" d="M0 0h260v260H0z"/><path fill="#7F9DC0" d="M0 150L60 70 110 128 165 40 260 150V200H0z"/><path fill="#fff" d="M165 40l-26 42 18-6 12 12 10-10 14 8zM60 70L43 93l14-3 9 6 14-1z"/><path fill="#4E7F6B" d="M0 172q60-34 130-10t130-14v50H0z"/><path fill="#3C78A8" d="M0 190h260v70H0z"/><path fill="none" stroke="#8FBEDF" stroke-width="4" d="M30 212h60M130 228h80M60 244h40"/><path fill="#F5EBDD" d="M125 0h10v260h-10zM0 122h260v9H0z"/></g>')
# the shield of Svaledal
a('<g transform="translate(0 -38)"><path fill="#1B2F5B" stroke="#F5EBDD" stroke-width="8" d="M580 62h120v74q0 58-60 88-60-30-60-88z"/><path fill="#F5EBDD" d="M592 104c22 0 38 8 48 22 10-14 26-22 48-22-18 8-30 20-34 38l10 48-20-26-20 26 8-48c-6-18-20-30-40-38z"/></g>')
def person(x,y,skin,hair,coat,style,chain=False,s=1):
    a(f'<g transform="translate({x} {y}) scale({s})">')
    if style=="long": a(f'<path fill="{hair}" d="M-44-108c0-62 88-62 88 0 0 36 10 58 14 76h-116c4-18 14-40 14-76z"/>')
    a(f'<path fill="{coat}" d="M-92 96c0-84 26-112 66-118h52c40 6 66 34 66 118z"/><path fill="#fff" d="M-24-22L0 26 24-22z"/><path fill="{skin}" d="M-16-50h32v30q-16 20-32 0z"/><ellipse cy="-86" rx="35" ry="42" fill="{skin}"/>')
    if style=="long": a(f'<path fill="{hair}" d="M-37-86c-4-58 78-60 74 0-10-20-24-30-40-31-14 2-28 12-34 31z"/>')
    elif style=="short": a(f'<path fill="{hair}" d="M-38-84c-8-64 84-66 76 0-4-12-8-20-14-25-18 5-34 5-48 0-6 5-10 13-14 25z"/>')
    else: a(f'<path fill="{hair}" d="M-37-76c-6-14-4-30 4-40 2 14 0 26-4 40zM37-76c6-14 4-30-4-40-2 14 0 26 4 40z"/><path fill="{hair}" d="M-31-72c6 40 56 40 62 0-10 14-52 14-62 0z"/>')
    a('<g fill="#2A2628"><circle cx="-13" cy="-88" r="3.600"/><circle cx="13" cy="-88" r="3.600"/></g><path fill="none" stroke="#7A3B2C" stroke-width="3" stroke-linecap="round" d="M-9-64q9 7 18 0"/>')
    if chain: a('<path fill="none" stroke="#E9B53C" stroke-width="7" stroke-dasharray="9 4" d="M-44-14Q0 96 44-14"/><circle cy="46" r="13" fill="#E9B53C"/>')
    a('</g>')
person(380,372,"#EFC3A0","#6B4A35","#3E5F57","short"); person(640,352,"#F2CBAA","#C98B3C","#1B2F5B","long",True,1.08); person(900,372,"#B97F58","#25211F","#7B3F4C","beard")
a('<path fill="#8A5630" d="M210 440h860l40 160H170z"/><path fill="#A86D3F" d="M190 424h900v26H190z"/>')
for x in (300,560,820): a(f'<path fill="#965F36" d="M{x-60} 474h280v104h-280z"/>')
for x in (300,556,980): a(f'<path fill="none" stroke="#22262E" stroke-width="5" stroke-linecap="round" d="M{x} 426q2-38 26-50"/><path stroke="#22262E" stroke-width="13" stroke-linecap="round" d="M{x+26} 376l9-7"/><circle cx="{x}" cy="419" r="4" fill="#{"D8432A" if x==556 else "56606E"}"/><path fill="#22262E" d="M{x-22} 422h44v7h-44z"/>')
for x,p in ((430,"#fff"),(720,"#fff"),(850,"#F5EBDD")): a(f'<path fill="{p}" d="M{x} 418l64-6 8 12h-66z"/>')
a('<path fill="#5C6F86" d="M0 596h1280v124H0z"/>')
# members, from behind
for x,h,c in ((90,"#8D8F96","#2F4672"),(310,"#3A2A22","#5B3A48"),(530,"#B07B3E","#24433F"),(750,"#2A2426","#3B4B63"),(970,"#D9D3C8","#6A4532"),(1190,"#6E4630","#27395F")):
    a(f'<path fill="{c}" d="M{x-98} 720c0-52 34-74 98-78 64 4 98 26 98 78z"/><path fill="{h}" d="M{x-37} 634c-10-68 84-68 74 0-4 22-18 32-37 32s-33-10-37-32z"/>')
a('</svg>'); print('\n'.join(o))
