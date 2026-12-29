// Tres bibliotecas sintéticas reproducibles: grupos (5 copias), grandes (videos), chicos (10.000).
const fs=require('fs'),p=require('path'),c=require('crypto');const base=process.argv[2];let s=777;
const r=()=>(s=(s*1103515245+12345)&0x7fffffff)/0x7fffffff;
const llenar=(k,t)=>{const kb=Buffer.alloc(16);kb.writeUInt32LE(k);return c.createCipheriv('aes-128-ctr',kb,Buffer.alloc(16)).update(Buffer.alloc(t))};
const poner=(...a)=>{const b=a.pop(),f=p.join(base,...a);fs.mkdirSync(p.dirname(f),{recursive:true});fs.writeFileSync(f,b)};
for(let i=0;i<100;i++){const b=llenar(i,Math.floor(5e5+r()*2e6));for(let j=0;j<5;j++)poner('grupos','c'+j,`IMG_${i}_${j}.jpg`,b)}
for(let i=0;i<5;i++){const b=llenar(1000+i,150e6+i*1e6);poner('grandes','a',`VID_${i}.mp4`,b);if(i<3)poner('grandes','b',`VID_${i} (1).mp4`,b);
 else{b[b.length-1]^=1;poner('grandes','b',`VID_${i} otro.mp4`,b)}}
for(let i=0;i<7500;i++){const b=llenar(5000+i,Math.floor(4e3+r()*36e3));poner('chicos','c'+i%50,`${i}.png`,b);if(i%3==0)poner('chicos','copias',String(i%20),`${i}.png`,b)}
