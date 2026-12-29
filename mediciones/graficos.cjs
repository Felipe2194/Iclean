// Dibuja los SVG del README a partir de los resultados medidos (mediciones/*.json).
// Uso: node mediciones/graficos.cjs
const fs=require('fs'),p=require('path');const aca=__dirname,out=p.join(aca,'..','docs','img');
const C={fondo:'#0a0a0a',pista:'#161616',rojo:'#dc1f3a',vivo:'#ff4057',tinta:'#f2f2f2',gris:'#8a8a8a',barra:'#5c5c5c'};
const F='ui-monospace,SFMono-Regular,Menlo,Consolas,monospace';
const leer=n=>{const f=p.join(aca,n);return fs.existsSync(f)?JSON.parse(fs.readFileSync(f,'utf8').replace(/^\uFEFF/,'')):null};
const t=(x,y,s,tam,col,extra='')=>`<text x="${x}" y="${y}" font-family="${F}" font-size="${tam}" fill="${col}" ${extra}>${s}</text>`;
const coma=(n,d)=>n.toFixed(d);
const nuestro=n=>n.startsWith('Iclean (Blood)');
const svg=(w,h,titulo,cuerpo)=>`<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 ${w} ${h}" role="img" aria-label="${titulo}"><title>${titulo}</title><rect width="${w}" height="${h}" fill="${C.fondo}"/>${cuerpo}</svg>\n`;
function panel(x,y,w,titulo,nota,filas,campo,texto){
  const xb=x+190,wb=w-190-100,max=Math.max(...filas.map(f=>f[campo]));let s=t(x,y,titulo.toUpperCase(),17,C.tinta,'font-weight="700" letter-spacing="1"')+t(x,y+20,nota,12,C.gris);
  filas.forEach((f,i)=>{const yy=y+40+i*28,n=nuestro(f.programa),l=Math.max(2,wb*f[campo]/max);
    s+=t(x,yy+13,f.programa.replace(' (Blood)','').replace('Iclean anterior (Rust)','Old Iclean (Rust)'),13,n?C.tinta:C.gris,n?'font-weight="700"':'')
      +`<rect x="${xb}" y="${yy}" width="${wb}" height="16" fill="${C.pista}"/><rect x="${xb}" y="${yy}" width="${l.toFixed(1)}" height="16" fill="${n?C.rojo:C.barra}"/>`
      +t(xb+wb+10,yy+13,texto(f[campo]),13,n?C.tinta:C.gris,n?'font-weight="700"':'')});return s}
const casos=[['fotos','Photos','1,500 files, 2 GB, pairs of duplicates'],['grupos','Many copies','500 files, 0.7 GB, five copies of each'],['grandes','Videos','10 files of 150 MB, some almost identical'],['chicos','Small files','10,000 files, 0.2 GB']];
for(const [suf,nombre,tit,un] of [['-disco','disco','Time to find duplicates on an external USB drive',v=>coma(v/1000,1)+' s'],['-memoria','memoria','Time to find duplicates with files already in memory',v=>Math.round(v)+' ms']]){
  const hay=casos.map(c=>[...c,leer(c[0]+suf+'.json')]).filter(c=>c[3]);let s='';
  hay.forEach((c,i)=>{s+=panel(48,50+i*180,764,c[1],c[2]+'. Less is better',c[3],'ms',un)});
  if(hay.length)fs.writeFileSync(p.join(out,nombre+'.svg'),svg(860,30+hay.length*180,tit,s))}
{const f=leer('fotos-disco.json');if(f){fs.writeFileSync(p.join(out,'peso.svg'),svg(860,390,'Program size and memory used',
 panel(48,50,764,'Program size','Command line, in MB (old Iclean: engine only). Less is better',f,'exe_mb',v=>coma(v,1)+' MB')+panel(48,230,764,'Peak memory','Scanning 1,500 photos, in MB. Less is better',f,'ram_mb',v=>coma(v,1)+' MB')))}}
