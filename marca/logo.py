# Uso: python marca/logo.py  (desde la raíz del repositorio)
# Dibuja el logo de iclean. Letras propias, hechas con arcos y rectas: no usan ninguna tipografía.
R='#dc1f3a';T='#f2f2f2';F='#0a0a0a';N='#0a0a0a'
S=22;RA=32;B=170;XH=B-2*RA-S  # trazo, radio del eje, línea base, altura de las minúsculas
cy=B-RA-S/2
def gota(cx,punta,ancho,c=R):
    r=ancho/2;cyg=punta+r*2.05
    return f'<path fill="{c}" d="M{cx:.2f} {punta:.2f}C{cx+r*.28:.2f} {punta+r*.75:.2f} {cx+r:.2f} {punta+r*1.25:.2f} {cx+r:.2f} {cyg:.2f}A{r:.2f} {r:.2f} 0 0 1 {cx-r:.2f} {cyg:.2f}C{cx-r:.2f} {punta+r*1.25:.2f} {cx-r*.28:.2f} {punta+r*.75:.2f} {cx:.2f} {punta:.2f}Z"/>'
def palabra(x,tinta):
    k=RA*.7071;p=[];g=15
    s=f'<rect x="{x}" y="{XH}" width="{S}" height="{B-XH}" fill="{tinta}"/>'+gota(x+S/2,24,32)
    x+=S+g
    c=x+S/2+RA; p.append(f'M{c+k:.2f} {cy-k:.2f}A{RA} {RA} 0 1 0 {c+k:.2f} {cy+k:.2f}'); x=c+k+S/2+g-4
    p.append(f'M{x+S/2:.2f} {42}V{B}'); x+=S+g
    c=x+S/2+RA; p.append(f'M{c-RA:.2f} {cy}H{c+RA:.2f}A{RA} {RA} 0 1 0 {c+k:.2f} {cy+k:.2f}'); x=c+RA+S/2+g-2
    c=x+S/2+RA; p.append(f'M{c+RA:.2f} {cy}A{RA} {RA} 0 1 0 {c+RA:.2f} {cy+.01}M{c+RA:.2f} {XH}V{B}'); x=c+RA+S/2+g
    p.append(f'M{x+S/2:.2f} {B}V{XH}M{x+S/2:.2f} {cy}A{RA} {RA} 0 0 1 {x+S/2+2*RA:.2f} {cy}V{B}'); x+=S+2*RA
    return s+f'<path d="{"".join(p)}" fill="none" stroke="{tinta}" stroke-width="{S}"/>',x
def svg(w,h,cuerpo,fondo=None,t='iclean'):
    return f'<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 {w:.0f} {h:.0f}" role="img" aria-label="{t}"><title>{t}</title>'+(f'<rect width="{w:.0f}" height="{h:.0f}" fill="{fondo}"/>' if fondo else '')+cuerpo+'</svg>\n'
import os
AQUI=os.path.dirname(os.path.abspath(__file__))
def guardar(n,s): open(os.path.join(AQUI,n),'w',encoding='utf8',newline='\n').write(s)
p,x=palabra(20,T); guardar('logo-sobre-negro.svg',svg(x+20,194,p,F))
p,x=palabra(20,N); guardar('logo-sobre-blanco.svg',svg(x+20,194,p))
# Ícono: una foto donde la gota es el sol. La "i" sola parecía una vela, y la gota sola es de Blood.
foto=f'<rect width="256" height="256" fill="{F}"/><rect x="24" y="24" width="208" height="208" fill="{T}"/><path d="M24 232V186L84 118L132 172L164 138L232 206V232Z" fill="{F}"/>'+gota(170,42,60)
guardar('icono.svg',svg(256,256,foto+f'<rect x="33" y="33" width="190" height="190" fill="none" stroke="{T}" stroke-width="18"/>'))
M='ui-monospace,SFMono-Regular,Menlo,Consolas,monospace'
p,x=palabra(0,T)
guardar('../docs/img/portada.svg',svg(860,330,f'<g transform="translate(48,20) scale(1.12)">{p}</g><text x="48" y="262" font-family="{M}" font-size="22" font-weight="700" letter-spacing="1" fill="{T}">UNA SOLA COPIA DE CADA FOTO.</text><text x="48" y="290" font-family="{M}" font-size="14" fill="#8a8a8a">Desde donde estén, hacia donde quieras. Escrito en Blood.</text>',F,'iclean: una sola copia de cada foto'))
