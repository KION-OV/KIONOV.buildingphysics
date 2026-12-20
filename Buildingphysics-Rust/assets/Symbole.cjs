// Convert the existing Lucide brand assets to pen strokes for egui.
const path=require('node:path'),fs=require('node:fs');
if(process.platform==='win32')process.env.PLAYWRIGHT_BROWSERS_PATH??=path.join(require('os').homedir(),'AppData/Local/ms-playwright');
const {chromium}=require('playwright');
process.chdir(__dirname);
const dir='../../../output/KIONOV/02 Grundlagen/Symbole/';
const local={
 thermometer:"M10 14V5a2 2 0 0 1 4 0v9a5 5 0 1 1-4 0 M12 11v6 M17 5h4 M17 9h3",
 bolt:"M14 2 4 14h7l-1 8 10-12h-7z",
 wind:"M3 8h8a2.5 2.5 0 1 0-2.5-2.5 M2 12h17a2.5 2.5 0 1 0-2.5-2.5 M4 16h10a2.5 2.5 0 1 1-2.5 2.5",
 sun:"M17 12a5 5 0 1 1-10 0 5 5 0 1 1 10 0 M12 1v3 M12 20v3 M1 12h3 M20 12h3 M4 4l2 2 M18 18l2 2 M4 20l2-2 M18 6l2-2",
 cube:"M12 2l9 5v10l-9 5-9-5V7z M12 22V12L3 7 M12 12l9-5",
 compare:"M3 4H21V20H3Z M12 4v16",
 insulation:"M3 4h18v16H3z M6 4v16 M18 4v16 M6 16l12-9 M6 10l8-6 M10 20l8-6",
 globe:"M21 12a9 9 0 1 1-18 0 9 9 0 0 1 18 0 M3 12h18 M12 3C6.5 9 6.5 15 12 21C17.5 15 17.5 9 12 3",
 info:"M21 12a9 9 0 1 1-18 0 9 9 0 0 1 18 0 M12 11v5 M12 7.5v.1",
 sound:"M3 9h4l5-4v14l-5-4H3z M16 8a6 6 0 0 1 0 8 M19 5a10 10 0 0 1 0 14",
 minus:"M4 12h16", right:"M9 5l7 7-7 7", back:"M15 5l-7 7 7 7",play:"M6 4l13 8-13 8z",stop:"M5 5h14v14H5Z",
 water:"M12 2C10 6 5 10 5 15a7 7 0 0 0 14 0C19 10 14 6 12 2Z",
 book:"M3 4h7l2 2 2-2h7v15h-7l-2 2-2-2H3Z M12 6v15",
 room:"M3 3h18v18H3z M11 3v12 M11 10h10 M3 15h5",
 fit:"M3 9V3h6 M15 3h6v6 M21 15v6h-6 M9 21H3v-6",
 save:"M4 3h13l4 4v14H4z M8 3v6h8V3 M8 21v-7h9v7"
};
(async()=>{
 const browser=await chromium.launch({args:['--disable-background-networking']});
 try{
 const page=await browser.newPage({offline:true});
 const shapes=Object.fromEntries(fs.readdirSync(dir).filter(x=>x.endsWith('.svg')).map(f=>[f.slice(0,-4),fs.readFileSync(dir+f,'utf8')]));
 for(const [k,s] of Object.entries(local))shapes[k]='<svg>'+s.split(/ (?=M)/).map(p=>'<path d="'+p+'"/>').join('')+'</svg>';
 const result=await page.evaluate(shapes=>{
  let out={};
  for(const [k,s] of Object.entries(shapes)){
   document.body.innerHTML=s;out[k]=[];
   for(const el of document.querySelectorAll('path,line,rect,polyline,polygon,circle,ellipse')){
    const n=Math.max(2,Math.ceil(el.getTotalLength()*1.25)),points=[];
    for(let i=0;i<=n;i++){let p=el.getPointAtLength(i/n*el.getTotalLength());points.push([+p.x.toFixed(3),+p.y.toFixed(3)])}
    out[k].push(points)
   }
  }return out
 },shapes);
 fs.writeFileSync('icons.json',JSON.stringify(result));console.log(Object.keys(result).length)
 fs.copyFileSync(dir+'Lucide-Lizenz.txt','Lucide-Lizenz.txt')
 }finally{await browser.close()}
})().catch(e=>{console.error(e);process.exitCode=1})
