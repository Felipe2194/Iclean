// Biblioteca sintética reproducible: 1500 archivos, un tercio repetidos.
const fs=require('fs'),p=require('path');const d=process.argv[2];let s=12345;const r=()=>(s=(s*1103515245+12345)&0x7fffffff)/0x7fffffff;
fs.mkdirSync(d,{recursive:true});const c=require('crypto');let n=0,b=0;
for(let i=0;i<1000;i++){const t=Math.floor(100e3+r()*2.5e6);const buf=c.createCipheriv('aes-128-ctr',Buffer.alloc(16,i&255),Buffer.alloc(16,i>>8)).update(Buffer.alloc(t));
const dir=p.join(d,'c'+(i%20));fs.mkdirSync(dir,{recursive:true});fs.writeFileSync(p.join(dir,`IMG_${i}.jpg`),buf);n++;b+=t;
if(i%2==0){const e=p.join(d,'copias',String(i%7));fs.mkdirSync(e,{recursive:true});fs.writeFileSync(p.join(e,`IMG_${i} (1).jpg`),buf);n++;b+=t}}
console.log(n,(b/1e9).toFixed(2)+' GB');
