// Dibuja los SVG del README a partir de los resultados medidos (mediciones/*.json).
// Uso: node mediciones/graficos.cjs
const fs=require('fs'),p=require('path');const aca=__dirname,out=p.join(aca,'..','docs','img');
const C={fondo:'#0a0a0a',pista:'#161616',rojo:'#dc1f3a',vivo:'#ff4057',tinta:'#f2f2f2',gris:'#8a8a8a',barra:'#5c5c5c'};
const F='ui-monospace,SFMono-Regular,Menlo,Consolas,monospace';
const leer=n=>{const f=p.join(aca,n);return fs.existsSync(f)?JSON.parse(fs.readFileSync(f,'utf8').replace(/^\uFEFF/,'')):null};
const t=(x,y,s,tam,col,extra='')=>`<text x="${x}" y="${y}" font-family="${F}" font-size="${tam}" fill="${col}" ${extra}>${s}</text>`;
const coma=(n,d)=>n.toFixed(d).replace('.',',');
const nuestro=n=>n.startsWith('Iclean (Blood)');
const svg=(w,h,titulo,cuerpo)=>`<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 ${w} ${h}" role="img" aria-label="${titulo}"><title>${titulo}</title><rect width="${w}" height="${h}" fill="${C.fondo}"/>${cuerpo}</svg>\n`;
function panel(x,y,w,titulo,nota,filas,campo,texto){
  const xb=x+190,wb=w-190-100,max=Math.max(...filas.map(f=>f[campo]));let s=t(x,y,titulo.toUpperCase(),17,C.tinta,'font-weight="700" letter-spacing="1"')+t(x,y+20,nota,12,C.gris);
  filas.forEach((f,i)=>{const yy=y+40+i*28,n=nuestro(f.programa),l=Math.max(2,wb*f[campo]/max);
    s+=t(x,yy+13,f.programa.replace(' (Blood)','').replace('Iclean anterior (Rust)','Iclean anterior'),13,n?C.tinta:C.gris,n?'font-weight="700"':'')
      +`<rect x="${xb}" y="${yy}" width="${wb}" height="16" fill="${C.pista}"/><rect x="${xb}" y="${yy}" width="${l.toFixed(1)}" height="16" fill="${n?C.rojo:C.barra}"/>`
      +t(xb+wb+10,yy+13,texto(f[campo]),13,n?C.tinta:C.gris,n?'font-weight="700"':'')});return s}
// Portada: el nombre en bloques, sin depender de ninguna fuente.
const L={I:['111','010','010','010','010','010','111'],C:['01111','10000','10000','10000','10000','10000','01111'],L:['10000','10000','10000','10000','10000','10000','11111'],E:['11111','10000','10000','11110','10000','10000','11111'],A:['01110','10001','10001','11111','10001','10001','10001'],N:['10001','11001','11001','10101','10011','10011','10001']};
{let s='',x=48;for(const c of 'ICLEAN'){L[c].forEach((f,j)=>[...f].forEach((b,i)=>{if(b==='1')s+=`<rect x="${x+i*18}" y="${56+j*18}" width="17" height="17" fill="${C.rojo}"/>`}));x+=(L[c][0].length+1)*18}
 s+=t(48,232,'UNA SOLA COPIA DE CADA FOTO.',22,C.tinta,'font-weight="700" letter-spacing="1"')+t(48,260,'Desde donde estén, hacia donde quieras. Escrito en Blood.',14,C.gris);
 fs.writeFileSync(p.join(out,'portada.svg'),svg(860,300,'Iclean: una sola copia de cada foto',s))}
const casos=[['fotos','Fotos','1.500 archivos, 2 GB, copias de a dos'],['grupos','Muchas copias','500 archivos, 0,7 GB, cinco copias de cada uno'],['grandes','Videos','10 archivos de 150 MB, algunos casi iguales'],['chicos','Archivos chicos','10.000 archivos, 0,2 GB']];
for(const [suf,nombre,tit,un] of [['-disco','disco','Tiempo para encontrar copias en un disco externo USB',v=>coma(v/1000,1)+' s'],['-memoria','memoria','Tiempo para encontrar copias con los archivos ya en memoria',v=>Math.round(v)+' ms']]){
  const hay=casos.map(c=>[...c,leer(c[0]+suf+'.json')]).filter(c=>c[3]);let s='';
  hay.forEach((c,i)=>{s+=panel(48,50+i*180,764,c[1],c[2]+'. Menos es mejor',c[3],'ms',un)});
  if(hay.length)fs.writeFileSync(p.join(out,nombre+'.svg'),svg(860,30+hay.length*180,tit,s))}
{const f=leer('fotos-disco.json');if(f){fs.writeFileSync(p.join(out,'peso.svg'),svg(860,390,'Tamaño del programa y memoria usada',
 panel(48,50,764,'Tamaño del programa','Línea de órdenes, en MB (del anterior, solo el motor). Menos es mejor',f,'exe_mb',v=>coma(v,1)+' MB')+panel(48,230,764,'Memoria máxima','Buscando en 1.500 fotos, en MB. Menos es mejor',f,'ram_mb',v=>coma(v,1)+' MB')))}}
